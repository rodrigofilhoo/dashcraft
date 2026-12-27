//! Additional M standard library functions: `Table.Profile`, `Table.View*`, `Uri.*`,
//! `Html.Table`, `Combiner.*`, `Lines.ToBinary`, `Diagnostics.*`, `Expression.*`, `Guid.*`,
//! `Type.*`, `Value.FromText`, `BinaryFormat.*`, and enumeration constants.

use std::collections::HashSet;
use std::sync::Arc;

use super::Builder;
use super::args::{
    arg, bool_arg, int_arg, items, list_arg, num_arg, req_func, req_list, req_record, req_table,
    req_text, text_arg,
};
use super::table::{build, table_value};
use super::table_ops::Column;
use crate::ast::PrimitiveType;
use crate::eval::interp::{Interp, convert_error};
use crate::merror::MError;
use crate::value::format::{number_to_text, value_to_text};
use crate::value::ops::{Forcer, sort_compare};
use crate::value::{
    BinaryValue, FunctionValue, Lazy, NativeImpl, RecordValue, TableValue, TypeKind, TypeValue,
    Value,
};

pub(super) fn register(b: &mut Builder) {
    // Table.*
    b.func(
        "Table.Profile",
        &["table", "?additionalAggregates"],
        table_profile,
    );
    b.func("Table.View", &["table", "handlers"], table_view);
    b.func("Table.ViewError", &["errorRecord"], table_view_error);
    b.func("Table.ViewFunction", &["function"], table_view_function);
    b.func(
        "Table.FromPartitions",
        &["partitionColumn", "partitions", "?partitionColumnType"],
        table_from_partitions,
    );
    b.func(
        "Table.AddKey",
        &["table", "columns", "isPrimary"],
        table_add_key,
    );
    b.func("Table.Keys", &["table"], table_keys);
    b.func("Table.ReplaceKeys", &["table", "keys"], table_replace_keys);

    // Combiner.*
    b.func(
        "Combiner.CombineTextByEachDelimiter",
        &["delimiters", "?quoteStyle"],
        combiner_each_delimiter,
    );
    b.func(
        "Combiner.CombineTextByLengths",
        &["lengths", "?template"],
        combiner_lengths,
    );
    b.func(
        "Combiner.CombineTextByPositions",
        &["positions", "?template"],
        combiner_positions,
    );
    b.func(
        "Combiner.CombineTextByRanges",
        &["ranges", "?template"],
        combiner_ranges,
    );

    // Lines.*
    b.func(
        "Lines.ToBinary",
        &[
            "lines",
            "?lineSeparator",
            "?encoding",
            "?includeByteOrderMark",
        ],
        lines_to_binary,
    );

    // Uri.*
    b.func("Uri.Parts", &["absoluteUri"], uri_parts);
    b.func("Uri.BuildQueryString", &["query"], uri_build_query_string);
    b.func("Uri.Combine", &["baseUri", "relativeUri"], uri_combine);
    b.func("Uri.EscapeDataString", &["data"], uri_escape_data_string);
    b.value(
        "Uri.Type",
        Value::Type(TypeValue::primitive(PrimitiveType::Text)),
    );

    // Guid.*
    b.func("Guid.From", &["value"], guid_from);
    b.value(
        "Guid.Type",
        Value::Type(TypeValue::primitive(PrimitiveType::Text)),
    );

    // Html.*
    b.func(
        "Html.Table",
        &["html", "columnNameSelectorPairs", "?options"],
        html_table,
    );

    // Diagnostics.*
    b.func("Diagnostics.ActivityId", &[], |_, _| {
        Ok(Value::text("00000000-0000-0000-0000-000000000000"))
    });
    b.func("Diagnostics.CorrelationId", &[], |_, _| {
        Ok(Value::text("00000000-0000-0000-0000-000000000000"))
    });

    // Expression.*
    b.func("Expression.Constant", &["value"], expression_constant);
    b.func("Expression.Identifier", &["name"], expression_identifier);

    // Value.*
    b.func("Value.FromText", &["text", "?culture"], value_from_text);

    // Type.*
    b.func("Type.ClosedRecord", &["type"], type_identity);
    b.func("Type.Facets", &["type"], |_, _| {
        Ok(Value::Record(RecordValue::empty()))
    });
    b.func("Type.ForFunction", &["signature", "min"], type_for_function);
    b.func("Type.ForRecord", &["fields", "open"], type_for_record);
    b.func("Type.FunctionParameters", &["type"], type_function_params);
    b.func(
        "Type.FunctionRequiredParameters",
        &["type"],
        type_function_req_params,
    );
    b.func("Type.FunctionReturn", &["type"], type_function_return);
    b.func("Type.IsOpenRecord", &["type"], |_, args| {
        let _ = req_type(args, 0)?;
        Ok(Value::Logical(false))
    });
    b.func("Type.ListItem", &["type"], |_, args| {
        let _ = req_type(args, 0)?;
        Ok(Value::Type(TypeValue::any()))
    });
    b.func("Type.RecordFields", &["type"], type_record_fields);
    b.func("Type.TableKeys", &["tableType"], |_, args| {
        let _ = req_type(args, 0)?;
        Ok(Value::list([]))
    });
    b.func("Type.TableRow", &["table"], type_table_row);
    b.func("Type.TableSchema", &["tableType"], type_table_schema);
    b.func(
        "Type.AddTableKey",
        &["table", "columns", "isPrimary"],
        |_, args| Ok(arg(args, 0).clone()),
    );
    b.func(
        "Type.ReplaceTableKeys",
        &["tableType", "keys"],
        |_, args| Ok(arg(args, 0).clone()),
    );
    b.func("Type.Union", &["types"], type_union);
    b.func("Type.OpenRecord", &["type"], type_identity);
    b.func("Type.ReplaceFacets", &["type", "facets"], |_, args| {
        let _ = req_type(args, 0)?;
        let _ = req_record(args, 1)?;
        Ok(arg(args, 0).clone())
    });
    b.func("Type.TablePartitionKey", &["tableType"], |_, args| {
        let _ = req_type(args, 0)?;
        Ok(Value::Null)
    });
    b.func(
        "Type.ReplaceTablePartitionKey",
        &["tableType", "partitionKey"],
        |_, args| {
            let _ = req_type(args, 0)?;
            Ok(arg(args, 0).clone())
        },
    );

    // Function.*
    b.func("Function.From", &["functionType", "function"], |_, args| {
        let _ = req_type(args, 0)?;
        let f = req_func(args, 1)?;
        Ok(Value::Function(f.clone()))
    });
    b.func(
        "Function.InvokeAfter",
        &["function", "delay"],
        |it, args| {
            let f = req_func(args, 0)?;
            let _ = arg(args, 1);
            it.call(f, &[])
        },
    );
    b.func("Function.IsDataSource", &["function"], |_, args| {
        let _ = req_func(args, 0)?;
        Ok(Value::Logical(false))
    });

    // Table.* extra
    b.func("Table.PartitionKey", &["table"], |_, args| {
        let _ = req_table(args, 0)?;
        Ok(Value::Null)
    });
    b.func(
        "Table.ReplacePartitionKey",
        &["table", "partitionKey"],
        |_, args| {
            let _ = req_table(args, 0)?;
            Ok(arg(args, 0).clone())
        },
    );
    b.func("Table.PartitionValues", &["table"], |it, args| {
        let _ = req_table(args, 0)?;
        let t = build(it, vec![])?;
        table_value(t)
    });
    b.func(
        "Table.WithErrorContext",
        &["value", "context"],
        |_, args| Ok(arg(args, 0).clone()),
    );

    // Value.* extra
    b.func("Value.Alternates", &["alternates"], |it, args| {
        let list = req_list(args, 0)?;
        let xs = items(it, list)?;
        Ok(xs.into_iter().next().unwrap_or(Value::Null))
    });
    b.func("Value.Expression", &["value"], |_, _| Ok(Value::Null));
    b.func("Value.Lineage", &["value"], |_, args| {
        Ok(arg(args, 0).clone())
    });
    b.func("Value.Optimize", &["value"], |_, args| {
        Ok(arg(args, 0).clone())
    });
    b.func("Value.Traits", &["value"], |it, _| {
        let t = build(it, vec![])?;
        table_value(t)
    });
    b.func("Value.Versions", &["value"], |it, _| {
        let t = build(it, vec![])?;
        table_value(t)
    });
    b.func("Value.VersionIdentity", &["value"], |_, args| {
        Ok(arg(args, 0).clone())
    });
    b.func("Value.ViewError", &["errorRecord"], |_, args| {
        let _ = req_record(args, 0)?;
        Ok(arg(args, 0).clone())
    });
    b.func("Value.ViewFunction", &["function"], |_, args| {
        let _ = req_func(args, 0)?;
        Ok(arg(args, 0).clone())
    });

    // Binary.* extra
    b.func(
        "Binary.InferContentType",
        &["source"],
        binary_infer_content_type,
    );
    b.func("Binary.View", &["binary", "handlers"], |_, args| {
        Ok(arg(args, 0).clone())
    });
    b.func("Binary.ViewError", &["errorRecord"], |_, args| {
        let _ = req_record(args, 0)?;
        Ok(arg(args, 0).clone())
    });
    b.func("Binary.ViewFunction", &["function"], |_, args| {
        let _ = req_func(args, 0)?;
        Ok(arg(args, 0).clone())
    });

    // BinaryFormat.*
    register_binary_formats(b);

    // Enumerations & types
    b.consts(&[
        ("ByteOrder.LittleEndian", 0.0),
        ("ByteOrder.BigEndian", 1.0),
        ("Compression.None", -1.0),
        ("Compression.GZip", 0.0),
        ("Compression.Deflate", 1.0),
        ("Compression.Snappy", 2.0),
        ("Compression.Brotli", 3.0),
        ("Compression.LZ4", 4.0),
        ("Compression.Zstandard", 5.0),
        ("LimitClauseKind.None", 0.0),
        ("LimitClauseKind.Top", 1.0),
        ("LimitClauseKind.LimitOffset", 2.0),
        ("LimitClauseKind.Limit", 3.0),
        ("LimitClauseKind.AnsiSql2008", 4.0),
        ("BufferMode.Eager", 1.0),
        ("BufferMode.Delayed", 2.0),
    ]);
    for name in [
        "ByteOrder.Type",
        "Compression.Type",
        "LimitClauseKind.Type",
        "Precision.Type",
        "BufferMode.Type",
    ] {
        b.value(
            name,
            Value::Type(TypeValue::primitive(PrimitiveType::Number)),
        );
    }
    for (name, val) in [
        ("WebMethod.Get", "GET"),
        ("WebMethod.Post", "POST"),
        ("WebMethod.Put", "PUT"),
        ("WebMethod.Delete", "DELETE"),
        ("WebMethod.Head", "HEAD"),
        ("WebMethod.Patch", "PATCH"),
    ] {
        b.value(name, Value::text(val));
    }
    b.value(
        "WebMethod.Type",
        Value::Type(TypeValue::primitive(PrimitiveType::Text)),
    );
    b.value("Culture.Current", Value::text("en-US"));
    b.value("TimeZone.Current", Value::text("+00:00"));
}

fn binary_infer_content_type(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let bin = arg(args, 0)
        .as_binary()
        .ok_or_else(|| convert_error(arg(args, 0), "Binary"))?;
    let bytes = bin.bytes(it.opts.limits.max_binary_bytes)?;
    let (content_type, ext) = if bytes.starts_with(b"%PDF-") {
        ("application/pdf", ".pdf")
    } else if bytes.starts_with(b"PK\x03\x04") {
        ("application/zip", ".zip")
    } else if bytes.starts_with(b"PAR1") {
        ("application/vnd.apache.parquet", ".parquet")
    } else if bytes
        .iter()
        .all(|b| !b.is_ascii_control() || matches!(b, b'\t' | b'\n' | b'\r'))
    {
        let trimmed = bytes.iter().copied().find(|b| !b.is_ascii_whitespace());
        if matches!(trimmed, Some(b'{' | b'[')) {
            ("application/json", ".json")
        } else {
            ("text/plain", ".txt")
        }
    } else {
        ("application/octet-stream", ".bin")
    };
    Ok(Value::Record(RecordValue::from_pairs([
        ("Content.Type", Value::text(content_type)),
        ("Extension", Value::text(ext)),
    ])?))
}

fn dynamic_fn(
    name: &'static str,
    params: &[(&'static str, bool)],
    f: impl Fn(&Interp, &[Value]) -> Result<Value, MError> + Send + Sync + 'static,
) -> Value {
    Value::Function(FunctionValue::native(
        name,
        params,
        NativeImpl::Dyn(Arc::new(f)),
    ))
}

fn req_type(args: &[Value], i: usize) -> Result<&TypeValue, MError> {
    arg(args, i)
        .as_type()
        .ok_or_else(|| convert_error(arg(args, i), "Type"))
}

// ---------------------------------------------------------------------------
// Table.Profile, Table.View, Table.FromPartitions, Keys
// ---------------------------------------------------------------------------

fn table_profile(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let t = req_table(args, 0)?;
    let _extra = list_arg(args, 1)?;
    let n_cols = t.column_count();

    let mut col_names = Vec::with_capacity(n_cols);
    let mut mins = Vec::with_capacity(n_cols);
    let mut maxs = Vec::with_capacity(n_cols);
    let mut avgs = Vec::with_capacity(n_cols);
    let mut stddevs = Vec::with_capacity(n_cols);
    let mut counts = Vec::with_capacity(n_cols);
    let mut null_counts = Vec::with_capacity(n_cols);
    let mut distinct_counts = Vec::with_capacity(n_cols);

    for c in 0..n_cols {
        it.tick()?;
        col_names.push(Lazy::Value(Value::Text(t.column_names()[c].clone())));
        let cells = t.column(c).unwrap_or(&[]);
        let mut non_null = Vec::new();
        let mut nulls = 0usize;
        let mut distinct = HashSet::new();
        let mut nums = Vec::new();

        for cell in cells {
            it.tick()?;
            let v = it.force_slot(cell)?;
            if v.is_null() {
                nulls += 1;
            } else {
                if let Some(n) = v.as_number()
                    && n.is_finite()
                {
                    nums.push(n);
                }
                distinct.insert(value_to_text(&v).unwrap_or_default());
                non_null.push(v);
            }
        }

        non_null.sort_by(sort_compare);
        let min_v = non_null.first().cloned().unwrap_or(Value::Null);
        let max_v = non_null.last().cloned().unwrap_or(Value::Null);
        let (avg_v, std_v) = if nums.is_empty() {
            (Value::Null, Value::Null)
        } else {
            let mean = nums.iter().sum::<f64>() / nums.len() as f64;
            let var = if nums.len() > 1 {
                nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (nums.len() - 1) as f64
            } else {
                0.0
            };
            (Value::Number(mean), Value::Number(var.sqrt()))
        };

        mins.push(Lazy::Value(min_v));
        maxs.push(Lazy::Value(max_v));
        avgs.push(Lazy::Value(avg_v));
        stddevs.push(Lazy::Value(std_v));
        counts.push(Lazy::Value(Value::Number(cells.len() as f64)));
        null_counts.push(Lazy::Value(Value::Number(nulls as f64)));
        distinct_counts.push(Lazy::Value(Value::Number(distinct.len() as f64)));
    }

    let cols: Vec<Column> = vec![
        (
            Arc::from("Column"),
            TypeValue::primitive(PrimitiveType::Text),
            Arc::new(col_names),
        ),
        (Arc::from("Min"), TypeValue::any(), Arc::new(mins)),
        (Arc::from("Max"), TypeValue::any(), Arc::new(maxs)),
        (
            Arc::from("Average"),
            TypeValue::primitive(PrimitiveType::Number),
            Arc::new(avgs),
        ),
        (
            Arc::from("StandardDeviation"),
            TypeValue::primitive(PrimitiveType::Number),
            Arc::new(stddevs),
        ),
        (
            Arc::from("Count"),
            TypeValue::primitive(PrimitiveType::Number),
            Arc::new(counts),
        ),
        (
            Arc::from("NullCount"),
            TypeValue::primitive(PrimitiveType::Number),
            Arc::new(null_counts),
        ),
        (
            Arc::from("DistinctCount"),
            TypeValue::primitive(PrimitiveType::Number),
            Arc::new(distinct_counts),
        ),
    ];
    table_value(build(it, cols)?)
}

fn table_view(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let base = arg(args, 0);
    let handlers = req_record(args, 1)?;
    if let Some(get_rows) = handlers.get("GetRows") {
        let f = it.force_slot(get_rows)?;
        if let Some(func) = f.as_function() {
            return it.call(func, &[]);
        }
    }
    if let Value::Table(t) = base.plain() {
        return Ok(Value::Table(t.clone()));
    }
    table_value(TableValue::empty(Vec::new())?)
}

fn table_view_error(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    Ok(Value::Record(req_record(args, 0)?.clone()))
}

fn table_view_function(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    Ok(Value::Function(req_func(args, 0)?.clone()))
}

fn table_from_partitions(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let part_col = req_text(args, 0)?;
    let parts = req_list(args, 1)?;
    let part_ty = arg(args, 2)
        .as_type()
        .cloned()
        .unwrap_or_else(TypeValue::any);
    let mut sub_tables = Vec::new();
    for pair in items(it, parts)? {
        let pair_list = pair.as_list().ok_or_else(|| convert_error(&pair, "List"))?;
        let elems = items(it, pair_list)?;
        if elems.len() < 2 {
            return Err(MError::expression(
                "Table.FromPartitions expects {partitionKey, table} pairs.",
            ));
        }
        let key_val = elems[0].clone();
        let t = elems[1]
            .as_table()
            .ok_or_else(|| convert_error(&elems[1], "Table"))?;
        let mut cols = super::table::columns_of(t);
        let key_cells = vec![Lazy::Value(key_val); t.row_count()];
        cols.insert(
            0,
            (Arc::from(part_col), part_ty.clone(), Arc::new(key_cells)),
        );
        sub_tables.push(build(it, cols)?);
    }
    table_value(crate::value::ops::combine_tables(&sub_tables)?)
}

fn table_add_key(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let t = req_table(args, 0)?;
    let _cols = req_list(args, 1)?;
    let _primary = bool_arg(args, 2)?;
    Ok(Value::Table(t.clone()))
}

fn table_keys(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let _t = req_table(args, 0)?;
    Ok(Value::list([]))
}

fn table_replace_keys(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let t = req_table(args, 0)?;
    let _keys = req_list(args, 1)?;
    Ok(Value::Table(t.clone()))
}

// ---------------------------------------------------------------------------
// Combiner.* & Lines.ToBinary
// ---------------------------------------------------------------------------

fn combiner_each_delimiter(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let delims: Vec<String> = items(it, req_list(args, 0)?)?
        .into_iter()
        .map(|v| value_to_text(&v).unwrap_or_default())
        .collect();
    Ok(dynamic_fn(
        "Combiner.CombineTextByEachDelimiter.Fn",
        &[("values", false)],
        move |it, a| {
            let vals = items(it, req_list(a, 0)?)?;
            let mut out = String::new();
            for (i, v) in vals.into_iter().enumerate() {
                if i > 0 {
                    let d = delims
                        .get(i - 1)
                        .or_else(|| delims.last())
                        .map(String::as_str)
                        .unwrap_or("");
                    out.push_str(d);
                }
                out.push_str(&value_to_text(&v).unwrap_or_default());
            }
            Ok(Value::text(out))
        },
    ))
}

fn combiner_lengths(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let lengths: Vec<usize> = items(it, req_list(args, 0)?)?
        .into_iter()
        .filter_map(|v| v.as_number().map(|n| n.max(0.0) as usize))
        .collect();
    let _template = text_arg(args, 1, "Combiner.CombineTextByLengths")?;
    Ok(dynamic_fn(
        "Combiner.CombineTextByLengths.Fn",
        &[("values", false)],
        move |it, a| {
            let vals = items(it, req_list(a, 0)?)?;
            let mut out = String::new();
            for (i, v) in vals.into_iter().enumerate() {
                let mut s = value_to_text(&v).unwrap_or_default();
                if let Some(&len) = lengths.get(i) {
                    let cur = s.chars().count();
                    if cur < len {
                        s.extend(std::iter::repeat_n(' ', len - cur));
                    } else if cur > len {
                        s = s.chars().take(len).collect();
                    }
                }
                out.push_str(&s);
            }
            Ok(Value::text(out))
        },
    ))
}

fn combiner_positions(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let _positions = req_list(args, 0)?;
    Ok(dynamic_fn(
        "Combiner.CombineTextByPositions.Fn",
        &[("values", false)],
        |it, a| {
            let vals = items(it, req_list(a, 0)?)?;
            let out: String = vals.into_iter().filter_map(|v| value_to_text(&v)).collect();
            Ok(Value::text(out))
        },
    ))
}

fn combiner_ranges(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let _ranges = req_list(args, 0)?;
    Ok(dynamic_fn(
        "Combiner.CombineTextByRanges.Fn",
        &[("values", false)],
        |it, a| {
            let vals = items(it, req_list(a, 0)?)?;
            let out: String = vals.into_iter().filter_map(|v| value_to_text(&v)).collect();
            Ok(Value::text(out))
        },
    ))
}

fn lines_to_binary(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let lines = req_list(args, 0)?;
    let sep = text_arg(args, 1, "Lines.ToBinary")?.unwrap_or("\r\n");
    let _enc = num_arg(args, 2)?;
    let include_bom = bool_arg(args, 3)?.unwrap_or(false);
    let mut joined = String::new();
    if include_bom {
        joined.push('\u{feff}');
    }
    for (i, item) in items(it, lines)?.into_iter().enumerate() {
        if i > 0 {
            joined.push_str(sep);
        }
        joined.push_str(&value_to_text(&item).unwrap_or_default());
    }
    Ok(Value::Binary(BinaryValue::from_bytes(joined.into_bytes())))
}

// ---------------------------------------------------------------------------
// Uri.*
// ---------------------------------------------------------------------------

fn uri_parts(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let raw = req_text(args, 0)?;
    let (without_frag, frag) = match raw.split_once('#') {
        Some((a, f)) => (a, f),
        None => (raw, ""),
    };
    let (base, query_str) = match without_frag.split_once('?') {
        Some((a, q)) => (a, q),
        None => (without_frag, ""),
    };
    let (scheme, rest) = base.split_once("://").unwrap_or(("", base));
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => {
            (h, p.parse::<f64>().unwrap_or(0.0))
        }
        _ => (
            authority,
            match scheme.to_ascii_lowercase().as_str() {
                "https" => 443.0,
                "http" => 80.0,
                _ => 0.0,
            },
        ),
    };
    let mut query_fields: Vec<(Arc<str>, Value)> = Vec::new();
    for pair in query_str.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        query_fields.push((Arc::<str>::from(k), Value::text(v)));
    }
    let query_rec = RecordValue::from_pairs(query_fields)?;
    let fields = vec![
        (Arc::<str>::from("Scheme"), Value::text(scheme)),
        (Arc::from("Host"), Value::text(host)),
        (Arc::from("Port"), Value::Number(port)),
        (Arc::from("Path"), Value::text(path)),
        (Arc::from("Query"), Value::Record(query_rec)),
        (Arc::from("Fragment"), Value::text(frag)),
        (Arc::from("UserName"), Value::text("")),
        (Arc::from("Password"), Value::text("")),
    ];
    Ok(Value::Record(RecordValue::from_pairs(fields)?))
}

fn uri_build_query_string(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let rec = req_record(args, 0)?;
    let mut pairs = Vec::new();
    for (k, slot) in rec.iter() {
        let v = it.force_slot(slot)?;
        let val = value_to_text(&v).unwrap_or_default();
        pairs.push(format!("{}={}", percent_encode(k), percent_encode(&val)));
    }
    Ok(Value::text(pairs.join("&")))
}

fn uri_combine(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let base = req_text(args, 0)?;
    let rel = req_text(args, 1)?;
    if rel.contains("://") {
        return Ok(Value::text(rel));
    }
    let trimmed_base = base.trim_end_matches('/');
    let trimmed_rel = rel.trim_start_matches('/');
    Ok(Value::text(format!("{trimmed_base}/{trimmed_rel}")))
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn uri_escape_data_string(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    Ok(Value::text(percent_encode(req_text(args, 0)?)))
}

// ---------------------------------------------------------------------------
// Guid.*, Html.Table, Expression.*, Value.FromText, Type.*
// ---------------------------------------------------------------------------

fn guid_from(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let Some(t) = text_arg(args, 0, "Guid.From")? else {
        return Ok(Value::Null);
    };
    let clean: String = t
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .chars()
        .filter(|c| *c != '-')
        .collect();
    if clean.len() != 32 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(MError::data_format("The input text is not a valid Guid."));
    }
    let formatted = format!(
        "{}-{}-{}-{}-{}",
        &clean[0..8],
        &clean[8..12],
        &clean[12..16],
        &clean[16..20],
        &clean[20..32]
    )
    .to_ascii_lowercase();
    Ok(Value::text(formatted))
}

fn html_table(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let html_val = arg(args, 0);
    let html = match html_val.plain() {
        Value::Text(s) => s.to_string(),
        Value::Binary(b) => {
            let bytes = b.bytes(it.opts.limits.max_binary_bytes)?;
            String::from_utf8_lossy(&bytes).into_owned()
        }
        other => return Err(convert_error(other, "Text")),
    };
    let pairs = req_list(args, 1)?;
    let mut col_specs = Vec::new();
    for p in items(it, pairs)? {
        let l = p.as_list().ok_or_else(|| convert_error(&p, "List"))?;
        let elems = items(it, l)?;
        if elems.len() < 2 {
            return Err(MError::expression(
                "Html.Table expects {columnName, selector} pairs.",
            ));
        }
        let name = elems[0]
            .as_text()
            .ok_or_else(|| convert_error(&elems[0], "Text"))?
            .to_owned();
        let sel = elems[1]
            .as_text()
            .ok_or_else(|| convert_error(&elems[1], "Text"))?
            .to_owned();
        col_specs.push((name, sel));
    }

    // Extract text from matching HTML tags (simple tag-name / td / tr extraction).
    let mut cols: Vec<Column> = Vec::with_capacity(col_specs.len());
    for (name, sel) in col_specs {
        let tag = sel
            .split(['.', '#', '[', ' ', ':'])
            .next()
            .unwrap_or("td")
            .trim();
        let open = format!("<{tag}");
        let close = format!("</{tag}>");
        let mut cells = Vec::new();
        let mut rest = html.as_str();
        while let Some(pos) = rest.to_ascii_lowercase().find(&open.to_ascii_lowercase()) {
            let after_open = &rest[pos + open.len()..];
            let Some(gt) = after_open.find('>') else {
                break;
            };
            let content_start = &after_open[gt + 1..];
            let Some(end_pos) = content_start
                .to_ascii_lowercase()
                .find(&close.to_ascii_lowercase())
            else {
                break;
            };
            let inner = strip_html_tags(&content_start[..end_pos]);
            cells.push(Lazy::Value(Value::text(inner.trim())));
            rest = &content_start[end_pos + close.len()..];
        }
        cols.push((
            Arc::from(name.as_str()),
            TypeValue::primitive(PrimitiveType::Text),
            Arc::new(cells),
        ));
    }
    let max_rows = cols.iter().map(|c| c.2.len()).max().unwrap_or(0);
    for c in &mut cols {
        let mut v = (*c.2).clone();
        while v.len() < max_rows {
            v.push(Lazy::Value(Value::Null));
        }
        c.2 = Arc::new(v);
    }
    table_value(build(it, cols)?)
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

fn expression_constant(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let v = arg(args, 0);
    let text = match v.plain() {
        Value::Null => "null".to_owned(),
        Value::Logical(b) => b.to_string(),
        Value::Number(n) => number_to_text(*n),
        Value::Decimal(d) => d.normalize().to_string(),
        Value::Text(t) => format!("\"{}\"", t.replace('"', "\"\"")),
        _ => value_to_text(v).unwrap_or_else(|| "null".to_owned()),
    };
    Ok(Value::text(text))
}

fn expression_identifier(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let name = req_text(args, 0)?;
    Ok(Value::text(crate::value::types::quote_name(name)))
}

fn value_from_text(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let v = arg(args, 0);
    let Some(t) = v.as_text() else {
        return Ok(v.clone());
    };
    let culture_tag = text_arg(args, 1, "Value.FromText")?;
    let culture = crate::culture::lookup_culture(culture_tag)?;
    let trimmed = t.trim();
    if trimmed.eq_ignore_ascii_case("true") {
        return Ok(Value::Logical(true));
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return Ok(Value::Logical(false));
    }
    if let Some(n) = crate::culture::parse_number_with_culture(trimmed, culture) {
        return Ok(Value::Number(n));
    }
    if let Some(d) = crate::culture::parse_date_with_culture(trimmed, culture) {
        return Ok(Value::Date(d));
    }
    Ok(Value::text(t))
}

fn type_identity(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    Ok(Value::Type(req_type(args, 0)?.clone()))
}

fn type_for_function(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let _sig = req_record(args, 0)?;
    let _min = int_arg(args, 1)?;
    Ok(Value::Type(TypeValue::primitive(PrimitiveType::Function)))
}

fn type_for_record(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let _fields = req_record(args, 0)?;
    let _open = bool_arg(args, 1)?;
    Ok(Value::Type(TypeValue::primitive(PrimitiveType::Record)))
}

fn type_function_params(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let ty = req_type(args, 0)?;
    if let TypeKind::Function(f) = ty.kind() {
        let fields: Vec<(Arc<str>, Value)> = f
            .params
            .iter()
            .map(|p| (p.name.clone(), Value::Type(p.ty.clone())))
            .collect();
        return Ok(Value::Record(RecordValue::from_pairs(fields)?));
    }
    Ok(Value::Record(RecordValue::empty()))
}

fn type_function_req_params(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let ty = req_type(args, 0)?;
    if let TypeKind::Function(f) = ty.kind() {
        let req_cnt = f.params.iter().filter(|p| !p.optional).count();
        return Ok(Value::Number(req_cnt as f64));
    }
    Ok(Value::Number(0.0))
}

fn type_function_return(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let ty = req_type(args, 0)?;
    if let TypeKind::Function(f) = ty.kind() {
        return Ok(Value::Type(f.ret.clone()));
    }
    Ok(Value::Type(TypeValue::any()))
}

fn type_record_fields(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let ty = req_type(args, 0)?;
    if let TypeKind::Record(r) = ty.kind() {
        let fields: Vec<(Arc<str>, Value)> = r
            .fields
            .iter()
            .map(|ft| (ft.name.clone(), Value::Type(ft.ty.clone())))
            .collect();
        return Ok(Value::Record(RecordValue::from_pairs(fields)?));
    }
    Ok(Value::Record(RecordValue::empty()))
}

fn type_table_row(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let _ty = req_type(args, 0)?;
    Ok(Value::Type(TypeValue::primitive(PrimitiveType::Record)))
}

fn type_table_schema(_: &Interp, args: &[Value]) -> Result<Value, MError> {
    let ty = req_type(args, 0)?;
    let mut names = Vec::new();
    let mut positions = Vec::new();
    let mut kinds = Vec::new();
    if let TypeKind::Table(t) = ty.kind() {
        for (i, (n, col_ty)) in t.columns.iter().enumerate() {
            names.push(Lazy::Value(Value::Text(n.clone())));
            positions.push(Lazy::Value(Value::Number(i as f64)));
            kinds.push(Lazy::Value(Value::text(col_ty.base().name())));
        }
    }
    let table = TableValue::new(
        vec![Arc::from("Name"), Arc::from("Position"), Arc::from("Kind")],
        vec![
            TypeValue::primitive(PrimitiveType::Text),
            TypeValue::primitive(PrimitiveType::Number),
            TypeValue::primitive(PrimitiveType::Text),
        ],
        vec![Arc::new(names), Arc::new(positions), Arc::new(kinds)],
    )?;
    table_value(table)
}

fn type_union(it: &Interp, args: &[Value]) -> Result<Value, MError> {
    let list = req_list(args, 0)?;
    let mut first: Option<TypeValue> = None;
    for v in items(it, list)? {
        if let Some(t) = v.as_type() {
            match &first {
                None => first = Some(t.clone()),
                Some(prev) if prev.same_as(t) => {}
                Some(_) => return Ok(Value::Type(TypeValue::any())),
            }
        }
    }
    Ok(Value::Type(first.unwrap_or_else(TypeValue::any)))
}

// ---------------------------------------------------------------------------
// BinaryFormat.*
// ---------------------------------------------------------------------------

fn binary_format_stub(name: &'static str, params: &'static [&'static str], b: &mut Builder) {
    let param_defs: Vec<(&'static str, bool)> = params
        .iter()
        .map(|p| match p.strip_prefix('?') {
            Some(n) => (n, true),
            None => (*p, false),
        })
        .collect();
    b.value(
        name,
        Value::Function(FunctionValue::native(
            name,
            &param_defs,
            NativeImpl::Dyn(Arc::new(move |_, args| {
                if params == ["binary"]
                    && let Some(bin) = arg(args, 0).as_binary()
                {
                    let _ = bin;
                    return Ok(Value::Null);
                }
                Ok(dynamic_fn(name, &[("binary", false)], |_, _| {
                    Ok(Value::Null)
                }))
            })),
        )),
    );
}

fn register_binary_formats(b: &mut Builder) {
    for (name, params) in [
        ("BinaryFormat.7BitEncodedSignedInteger", &["binary"][..]),
        ("BinaryFormat.7BitEncodedUnsignedInteger", &["binary"][..]),
        ("BinaryFormat.Binary", &["?length"][..]),
        ("BinaryFormat.Byte", &["binary"][..]),
        ("BinaryFormat.ByteOrder", &["binaryFormat", "byteOrder"][..]),
        (
            "BinaryFormat.Choice",
            &[
                "binaryFormat",
                "chooseFunction",
                "?type",
                "?combineFunction",
            ][..],
        ),
        ("BinaryFormat.Decimal", &["binary"][..]),
        ("BinaryFormat.Double", &["binary"][..]),
        (
            "BinaryFormat.Group",
            &["binaryFormat", "group", "?extra", "?lastKey"][..],
        ),
        ("BinaryFormat.Length", &["binaryFormat", "length"][..]),
        (
            "BinaryFormat.List",
            &["binaryFormat", "?countOrCondition"][..],
        ),
        ("BinaryFormat.Null", &["binary"][..]),
        ("BinaryFormat.Record", &["record"][..]),
        ("BinaryFormat.SignedInteger16", &["binary"][..]),
        ("BinaryFormat.SignedInteger32", &["binary"][..]),
        ("BinaryFormat.SignedInteger64", &["binary"][..]),
        ("BinaryFormat.Single", &["binary"][..]),
        ("BinaryFormat.Text", &["length", "?encoding"][..]),
        ("BinaryFormat.Transform", &["binaryFormat", "function"][..]),
        ("BinaryFormat.UnsignedInteger16", &["binary"][..]),
        ("BinaryFormat.UnsignedInteger32", &["binary"][..]),
        ("BinaryFormat.UnsignedInteger64", &["binary"][..]),
    ] {
        binary_format_stub(name, params, b);
    }
}
