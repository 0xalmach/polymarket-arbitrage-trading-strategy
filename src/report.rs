//! Tiny ASCII table / number formatting helpers for the demos.

/// Format USDC with sign and two decimals, e.g. `+$12.34`.
pub fn usd(x: f64) -> String {
    let sign = if x < 0.0 { "-" } else { "" };
    format!("{sign}${:.2}", x.abs())
}

/// Format signed USDC, e.g. `+$1.20` / `-$0.40`.
pub fn pnl(x: f64) -> String {
    let sign = if x < 0.0 { "-" } else { "+" };
    format!("{sign}${:.2}", x.abs())
}

pub fn pct(x: f64) -> String {
    format!("{:.2}%", x * 100.0)
}

/// Simple left/right aligned ASCII table.
pub struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    pub fn new<S: Into<String>>(headers: impl IntoIterator<Item = S>) -> Self {
        Self {
            headers: headers.into_iter().map(Into::into).collect(),
            rows: vec![],
        }
    }

    pub fn row<S: Into<String>>(&mut self, cells: impl IntoIterator<Item = S>) -> &mut Self {
        self.rows.push(cells.into_iter().map(Into::into).collect());
        self
    }

    pub fn render(&self) -> String {
        let n = self.headers.len();
        let mut w: Vec<usize> = self.headers.iter().map(|h| h.chars().count()).collect();
        for r in &self.rows {
            for (i, c) in r.iter().enumerate().take(n) {
                w[i] = w[i].max(c.chars().count());
            }
        }
        let sep: String = w
            .iter()
            .map(|&x| "-".repeat(x + 2))
            .collect::<Vec<_>>()
            .join("+");
        let line = |cells: &[String]| -> String {
            cells
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let pad = w[i] - c.chars().count();
                    if i == 0 {
                        format!(" {}{} ", c, " ".repeat(pad))
                    } else {
                        format!(" {}{} ", " ".repeat(pad), c)
                    }
                })
                .collect::<Vec<_>>()
                .join("|")
        };
        let mut out = String::new();
        out.push_str(&format!("+{sep}+\n|{}|\n+{sep}+\n", line(&self.headers)));
        for r in &self.rows {
            out.push_str(&format!("|{}|\n", line(r)));
        }
        out.push_str(&format!("+{sep}+\n"));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_money() {
        assert_eq!(usd(1234.5), "$1234.50");
        assert_eq!(pnl(-0.4), "-$0.40");
        assert_eq!(pnl(3.0), "+$3.00");
        assert_eq!(pct(0.0123), "1.23%");
    }

    #[test]
    fn table_aligns() {
        let mut t = Table::new(["a", "bb"]);
        t.row(["xyz", "1"]);
        let s = t.render();
        assert!(s.contains("| xyz |  1 |"));
    }
}
