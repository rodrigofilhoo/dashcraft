//! Visual calculation DAX functions: `RUNNINGSUM`, `MOVINGAVERAGE`,
//! `PREVIOUS`, `NEXT`, `FIRST`, `LAST`, `COLLAPSE`, `COLLAPSEALL`,
//! `EXPAND`, `EXPANDALL`, `LOOKUP`.
//!
//! These functions operate on the active visual calculation grid
//! ([`Env::visual_calc`]), or fall back to the innermost [`RowFrame`]'s
//! virtual table when called inside a DAX row iterator such as `ADDCOLUMNS`
//! or `SUMX`.

use std::sync::Arc;

use pbi_engine::Value;

use super::{Builtin, arg, arity, scalar_fn};
use crate::eval::context::{Env, RowFrame, VisualCalcGrid};
use crate::eval::error::Result;
use crate::eval::interp::{Interp, Val};
use crate::eval::table::RowPos;
use crate::syntax::{Expr, ExprKind};

pub(super) const BUILTINS: &[Builtin] = &[
    scalar_fn("RUNNINGSUM", runningsum),
    scalar_fn("MOVINGAVERAGE", movingaverage),
    scalar_fn("PREVIOUS", previous),
    scalar_fn("NEXT", next),
    scalar_fn("FIRST", first),
    scalar_fn("LAST", last),
    scalar_fn("COLLAPSE", collapse),
    scalar_fn("COLLAPSEALL", collapseall),
    scalar_fn("EXPAND", expand),
    scalar_fn("EXPANDALL", expandall),
    scalar_fn("LOOKUP", lookup),
];

type R = Result<Val>;

enum RowSource<'a> {
    Visual(&'a Arc<VisualCalcGrid>, usize),
    Table(RowFrame, usize, usize),
    Single,
}

fn active_source(env: &Env) -> RowSource<'_> {
    if let Some((grid, idx)) = &env.visual_calc {
        return RowSource::Visual(grid, *idx);
    }
    if let Some(frame) = env.rows.innermost() {
        let len = frame.table().row_count();
        let cur = match frame.pos {
            RowPos::Base(p) | RowPos::Item(p) => p,
        };
        if len > 0 && cur < len {
            return RowSource::Table(frame.clone(), cur, len);
        }
    }
    RowSource::Single
}

fn eval_at(
    i: &Interp<'_>,
    env: &Env,
    src: &RowSource<'_>,
    row: usize,
    expr: &Expr,
) -> Result<Value> {
    match src {
        RowSource::Visual(grid, _) => i.scalar(&env.with_visual_calc(Arc::clone(grid), row), expr),
        RowSource::Table(frame, _, _) => {
            let mut next = frame.clone();
            next.pos = match frame.pos {
                RowPos::Base(_) => RowPos::Base(row),
                RowPos::Item(_) => RowPos::Item(row),
            };
            i.scalar(&env.with_row(next), expr)
        }
        RowSource::Single => i.scalar(env, expr),
    }
}

fn is_keyword_arg(e: &Expr, keywords: &[&str]) -> bool {
    match &e.unparen().kind {
        ExprKind::Keyword(k) => keywords.iter().any(|kw| k.eq_ignore_ascii_case(kw)),
        ExprKind::ColumnRef {
            table: None,
            column,
        } => keywords.iter().any(|kw| column.eq_ignore_ascii_case(kw)),
        _ => false,
    }
}

fn to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(n) => Some(*n as f64),
        Value::Double(n) if n.is_finite() => Some(*n),
        Value::Decimal(d) => Some(*d as f64 / 10_000.0),
        Value::Boolean(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn sum_rows(
    i: &Interp<'_>,
    env: &Env,
    src: &RowSource<'_>,
    rows: impl Iterator<Item = usize>,
    expr: &Expr,
) -> Result<Value> {
    let mut sum = 0.0_f64;
    let mut any = false;
    let mut all_int = true;
    let mut int_sum = 0_i64;
    for r in rows {
        let v = eval_at(i, env, src, r, expr)?;
        match v {
            Value::Blank => {}
            Value::Integer(n) => {
                any = true;
                sum += n as f64;
                if let Some(s) = int_sum.checked_add(n) {
                    int_sum = s;
                } else {
                    all_int = false;
                }
            }
            other => {
                if let Some(n) = to_f64(&other) {
                    any = true;
                    all_int = false;
                    sum += n;
                }
            }
        }
    }
    if !any {
        Ok(Value::Blank)
    } else if all_int {
        Ok(Value::Integer(int_sum))
    } else {
        Ok(Value::Double(sum))
    }
}

fn runningsum(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("RUNNINGSUM", args, 1, 4)?;
    let expr = arg("RUNNINGSUM", args, 0)?;
    let src = active_source(env);
    let cur = match &src {
        RowSource::Visual(_, idx) | RowSource::Table(_, idx, _) => *idx,
        RowSource::Single => 0,
    };
    let val = sum_rows(i, env, &src, 0..=cur, expr)?;
    Ok(Val::Scalar(val))
}

fn movingaverage(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("MOVINGAVERAGE", args, 2, 6)?;
    let expr = arg("MOVINGAVERAGE", args, 0)?;
    let win_val = i.scalar(env, arg("MOVINGAVERAGE", args, 1)?)?;
    let window = to_f64(&win_val).unwrap_or(1.0).max(1.0) as usize;
    let include_current = match args.get(2) {
        Some(a)
            if !is_keyword_arg(
                a,
                &[
                    "ROWS",
                    "COLUMNS",
                    "ROWS_COLUMNS",
                    "COLUMNS_ROWS",
                    "DEFAULT",
                    "FIRST",
                    "LAST",
                    "NONE",
                    "HIGHESTPARENT",
                    "LOWESTPARENT",
                ],
            ) =>
        {
            matches!(i.scalar(env, a)?, Value::Boolean(true))
        }
        _ => true,
    };

    let src = active_source(env);
    let cur = match &src {
        RowSource::Visual(_, idx) | RowSource::Table(_, idx, _) => *idx,
        RowSource::Single => 0,
    };
    let end = if include_current { cur + 1 } else { cur };
    let start = end.saturating_sub(window);
    if start >= end {
        return Ok(Val::Scalar(Value::Blank));
    }
    let mut sum = 0.0_f64;
    let mut count = 0_usize;
    for r in start..end {
        if let Some(n) = to_f64(&eval_at(i, env, &src, r, expr)?) {
            sum += n;
            count += 1;
        }
    }
    if count == 0 {
        Ok(Val::Scalar(Value::Blank))
    } else {
        Ok(Val::Scalar(Value::Double(sum / count as f64)))
    }
}

fn eval_steps(i: &Interp<'_>, env: &Env, args: &[Expr]) -> Result<usize> {
    let Some(a) = args.get(1) else {
        return Ok(1);
    };
    if is_keyword_arg(
        a,
        &[
            "ROWS",
            "COLUMNS",
            "ROWS_COLUMNS",
            "COLUMNS_ROWS",
            "DEFAULT",
            "FIRST",
            "LAST",
            "NONE",
            "HIGHESTPARENT",
            "LOWESTPARENT",
        ],
    ) {
        return Ok(1);
    }
    let v = i.scalar(env, a)?;
    Ok(to_f64(&v).unwrap_or(1.0).max(0.0) as usize)
}

fn previous(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("PREVIOUS", args, 1, 5)?;
    let expr = arg("PREVIOUS", args, 0)?;
    let steps = eval_steps(i, env, args)?;
    let src = active_source(env);
    let cur = match &src {
        RowSource::Visual(_, idx) | RowSource::Table(_, idx, _) => *idx,
        RowSource::Single => return Ok(Val::Scalar(Value::Blank)),
    };
    if cur < steps {
        return Ok(Val::Scalar(Value::Blank));
    }
    let val = eval_at(i, env, &src, cur - steps, expr)?;
    Ok(Val::Scalar(val))
}

fn next(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("NEXT", args, 1, 5)?;
    let expr = arg("NEXT", args, 0)?;
    let steps = eval_steps(i, env, args)?;
    let src = active_source(env);
    let (cur, len) = match &src {
        RowSource::Visual(grid, idx) => (*idx, grid.rows.len()),
        RowSource::Table(_, idx, len) => (*idx, *len),
        RowSource::Single => return Ok(Val::Scalar(Value::Blank)),
    };
    let target = cur + steps;
    if target >= len {
        return Ok(Val::Scalar(Value::Blank));
    }
    let val = eval_at(i, env, &src, target, expr)?;
    Ok(Val::Scalar(val))
}

fn first(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("FIRST", args, 1, 4)?;
    let expr = arg("FIRST", args, 0)?;
    let src = active_source(env);
    let len = match &src {
        RowSource::Visual(grid, _) => grid.rows.len(),
        RowSource::Table(_, _, len) => *len,
        RowSource::Single => 1,
    };
    if len == 0 {
        return Ok(Val::Scalar(Value::Blank));
    }
    Ok(Val::Scalar(eval_at(i, env, &src, 0, expr)?))
}

fn last(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("LAST", args, 1, 4)?;
    let expr = arg("LAST", args, 0)?;
    let src = active_source(env);
    let len = match &src {
        RowSource::Visual(grid, _) => grid.rows.len(),
        RowSource::Table(_, _, len) => *len,
        RowSource::Single => 1,
    };
    if len == 0 {
        return Ok(Val::Scalar(Value::Blank));
    }
    Ok(Val::Scalar(eval_at(i, env, &src, len - 1, expr)?))
}

fn collapse(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("COLLAPSE", args, 1, 2)?;
    let expr = arg("COLLAPSE", args, 0)?;
    let src = active_source(env);
    match &src {
        RowSource::Visual(grid, idx) => {
            if let Some(Some(parent)) = grid.parents.get(*idx) {
                Ok(Val::Scalar(eval_at(i, env, &src, *parent, expr)?))
            } else {
                Ok(Val::Scalar(sum_rows(
                    i,
                    env,
                    &src,
                    0..grid.rows.len(),
                    expr,
                )?))
            }
        }
        RowSource::Table(_, _, len) => Ok(Val::Scalar(sum_rows(i, env, &src, 0..*len, expr)?)),
        RowSource::Single => Ok(Val::Scalar(eval_at(i, env, &src, 0, expr)?)),
    }
}

fn collapseall(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("COLLAPSEALL", args, 1, 2)?;
    let expr = arg("COLLAPSEALL", args, 0)?;
    let src = active_source(env);
    match &src {
        RowSource::Visual(grid, _) => {
            if let Some(root) = grid.levels.iter().position(|&lvl| lvl == 0) {
                Ok(Val::Scalar(eval_at(i, env, &src, root, expr)?))
            } else {
                Ok(Val::Scalar(sum_rows(
                    i,
                    env,
                    &src,
                    0..grid.rows.len(),
                    expr,
                )?))
            }
        }
        RowSource::Table(_, _, len) => Ok(Val::Scalar(sum_rows(i, env, &src, 0..*len, expr)?)),
        RowSource::Single => Ok(Val::Scalar(eval_at(i, env, &src, 0, expr)?)),
    }
}

fn expand(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("EXPAND", args, 1, 2)?;
    let expr = arg("EXPAND", args, 0)?;
    let src = active_source(env);
    match &src {
        RowSource::Visual(grid, idx) => {
            let children: Vec<usize> = grid
                .parents
                .iter()
                .enumerate()
                .filter_map(|(r, p)| (*p == Some(*idx)).then_some(r))
                .collect();
            if children.is_empty() {
                Ok(Val::Scalar(eval_at(i, env, &src, *idx, expr)?))
            } else {
                Ok(Val::Scalar(sum_rows(
                    i,
                    env,
                    &src,
                    children.into_iter(),
                    expr,
                )?))
            }
        }
        RowSource::Table(_, idx, _) => Ok(Val::Scalar(eval_at(i, env, &src, *idx, expr)?)),
        RowSource::Single => Ok(Val::Scalar(eval_at(i, env, &src, 0, expr)?)),
    }
}

fn expandall(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("EXPANDALL", args, 1, 2)?;
    let expr = arg("EXPANDALL", args, 0)?;
    let src = active_source(env);
    match &src {
        RowSource::Visual(grid, idx) => {
            let mut leaves = Vec::new();
            let has_children = |node: usize| grid.parents.contains(&Some(node));
            let is_descendant = |mut node: usize| -> bool {
                let mut steps = 0;
                while let Some(Some(p)) = grid.parents.get(node) {
                    if *p == *idx {
                        return true;
                    }
                    node = *p;
                    steps += 1;
                    if steps > grid.rows.len() {
                        break;
                    }
                }
                false
            };
            for r in 0..grid.rows.len() {
                if (r == *idx || is_descendant(r)) && !has_children(r) {
                    leaves.push(r);
                }
            }
            if leaves.is_empty() {
                Ok(Val::Scalar(eval_at(i, env, &src, *idx, expr)?))
            } else {
                Ok(Val::Scalar(sum_rows(
                    i,
                    env,
                    &src,
                    leaves.into_iter(),
                    expr,
                )?))
            }
        }
        RowSource::Table(_, idx, _) => Ok(Val::Scalar(eval_at(i, env, &src, *idx, expr)?)),
        RowSource::Single => Ok(Val::Scalar(eval_at(i, env, &src, 0, expr)?)),
    }
}

fn lookup(i: &Interp<'_>, env: &Env, args: &[Expr]) -> R {
    arity("LOOKUP", args, 1, usize::MAX)?;
    let expr = arg("LOOKUP", args, 0)?;
    let src = active_source(env);
    let pairs: Vec<(&Expr, Value)> = args[1..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[col, val]| Ok((col, i.scalar(env, val)?)))
        .collect::<Result<_>>()?;
    let len = match &src {
        RowSource::Visual(grid, _) => grid.rows.len(),
        RowSource::Table(_, _, len) => *len,
        RowSource::Single => 1,
    };
    for r in 0..len {
        let mut matched = true;
        for (col_expr, target) in &pairs {
            let v = eval_at(i, env, &src, r, col_expr)?;
            if !v.dax_eq(target).unwrap_or(false) {
                matched = false;
                break;
            }
        }
        if matched {
            return Ok(Val::Scalar(eval_at(i, env, &src, r, expr)?));
        }
    }
    Ok(Val::Scalar(Value::Blank))
}
