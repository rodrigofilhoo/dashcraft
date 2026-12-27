//! Independently written multi-point selection (REIMPLEMENTED).
//!
//! Incorporates `Open BI/spec 1/app/src/mechanics/selection.rs` verbatim (with safe label
//! lookup for DashCraft's no-panic rule).

pub const SELECTION_LIMIT: usize = 3500;

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// (visual index, point index)
    pub points: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Replaced,
    Added,
    Removed,
    Refused,
}

impl Selection {
    pub fn click(&mut self, visual: usize, point: usize, additive: bool) -> Outcome {
        if !additive {
            self.points = vec![(visual, point)];
            return Outcome::Replaced;
        }
        if let Some(i) = self.points.iter().position(|p| *p == (visual, point)) {
            self.points.remove(i);
            return Outcome::Removed;
        }
        // Points in other visuals count toward the limit only for additive clicks.
        let others = self.points.iter().filter(|p| p.0 != visual).count();
        let own = self.points.iter().filter(|p| p.0 == visual).count();
        if others + own + 1 > SELECTION_LIMIT {
            return Outcome::Refused;
        }
        self.points.push((visual, point));
        Outcome::Added
    }

    /// Build the IN filter for one visual's selected categories.
    #[must_use]
    pub fn in_filter(
        &self,
        visual: usize,
        entity: &str,
        column: &str,
        labels: &[&str],
    ) -> serde_json::Value {
        let values: Vec<serde_json::Value> = self
            .points
            .iter()
            .filter(|p| p.0 == visual)
            .filter_map(|p| labels.get(p.1))
            .map(|label| {
                serde_json::json!([{"Literal": {"Value": format!("'{}'", label.replace('\'', "''"))}}])
            })
            .collect();
        serde_json::json!({
            "In": {
                "Expressions": [{
                    "Column": {
                        "Expression": {"SourceRef": {"Entity": entity}},
                        "Property": column
                    }
                }],
                "Values": values
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn additive_union_difference_and_limit() {
        let mut sel = Selection::default();
        assert_eq!(sel.click(0, 1, false), Outcome::Replaced);
        assert_eq!(sel.click(0, 2, true), Outcome::Added);
        assert_eq!(sel.click(1, 0, true), Outcome::Added);
        assert_eq!(sel.points.len(), 3);
        assert_eq!(sel.click(0, 1, true), Outcome::Removed);
        assert_eq!(sel.points, vec![(0, 2), (1, 0)]);

        let filter = sel.in_filter(0, "Product", "Category", &["A", "B", "C"]);
        assert_eq!(filter["In"]["Values"][0][0]["Literal"]["Value"], "'C'");
    }

    #[test]
    fn refuses_beyond_3500_points() {
        let mut sel = Selection {
            points: (0..SELECTION_LIMIT).map(|i| (0, i)).collect(),
        };
        assert_eq!(sel.click(1, 0, true), Outcome::Refused);
        assert_eq!(sel.points.len(), SELECTION_LIMIT);
    }
}
