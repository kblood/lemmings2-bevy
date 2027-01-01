//! Solutions of levels as text, for the demo and the solver: see `demo/README.md`.

/// A skill for a lemming, given right after the pass with this number (the first is 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub pass: usize,
    pub skill: u16,
    pub lemming: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// In the order they are given.
    pub steps: Vec<Step>,
    /// The pass in which a demo may end (`#slut`).
    pub end: Option<usize>,
}

impl Plan {
    /// Reads lines `pass skill lemming`, the skill in hexadecimal. `#` starts a comment.
    pub fn parse(text: &str) -> Result<Plan, String> {
        let mut plan = Plan::default();
        for line in text.lines() {
            let wrong = || format!("not a line of a plan: {line}");
            if let Some(end) = line.strip_prefix("#slut ") {
                plan.end = Some(end.trim().parse().map_err(|_| wrong())?);
                continue;
            }
            let words: Vec<_> = line.split('#').next().unwrap_or("").split_whitespace().collect();
            match words[..] {
                [] => {}
                [pass, skill, lemming] => plan.steps.push(Step {
                    pass: pass.parse().map_err(|_| wrong())?,
                    skill: u16::from_str_radix(skill, 16).map_err(|_| wrong())?,
                    lemming: lemming.parse().map_err(|_| wrong())?,
                }),
                _ => return Err(wrong()),
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_are_read() {
        let p = Plan::parse("# bane 9: 1/60 reddet\n#slut 70\n\n5 1f 0\n60 02 11  # igen\n").unwrap();
        assert_eq!(p.end, Some(70));
        assert_eq!(p.steps, [Step { pass: 5, skill: 0x1f, lemming: 0 }, Step { pass: 60, skill: 2, lemming: 11 }]);
        assert_eq!(Plan::parse(""), Ok(Plan::default()));
        for bad in ["5 1f", "5 xx 0", "-1 02 0", "#slut snart", "1 2 3 4"] {
            assert!(Plan::parse(bad).is_err(), "{bad}");
        }
    }
}
