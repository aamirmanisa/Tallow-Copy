//! EU AI Act annotation validation compiler pass.
//!
//! Validates @ai_risk_level annotations on functions:
//! - E1400: unknown risk level
//! - E1401: .prohibited risk level is a compile error
//! - E1402: .high risk level missing required fields
//! - W1400: .limited without transparency: true
//! - W1401: AI-related function name without @ai_risk_level annotation

use crate::ast::*;
use crate::error::Diagnostics;

// ── AI-related function name keywords ────────────────────────────────────────

const AI_KEYWORDS: &[&str] = &[
    "predict", "classify", "score", "recommend", "detect",
    "recognize", "generate", "infer", "train", "evaluate_model",
];

const VALID_RISK_LEVELS: &[&str] = &[
    "prohibited", "high", "limited", "minimal",
];

const HIGH_RISK_REQUIRED_FIELDS: &[&str] = &[
    "human_oversight", "risk_assessment", "data_governance", "transparency",
];

// ── Pass ─────────────────────────────────────────────────────────────────────

pub struct AiActPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
}

impl<'a> AiActPass<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            diags: Diagnostics::new(),
        }
    }

    /// Run the AI Act pass. Returns diagnostics.
    pub fn check(mut self) -> Diagnostics {
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.validate_fn(f),
                Item::Impl(imp) => {
                    for m in &imp.methods {
                        self.validate_fn(m);
                    }
                }
                _ => {}
            }
        }
        self.diags
    }

    fn validate_fn(&mut self, f: &FnDecl) {
        let ai_anns: Vec<&Annotation> = f.annotations.iter()
            .filter(|a| a.name == "ai_risk_level")
            .collect();

        if ai_anns.is_empty() {
            // W1401: check if function name contains AI keywords
            self.check_ai_keyword_warning(f);
            return;
        }

        for ann in &ai_anns {
            self.validate_annotation(ann, &f.name);
        }
    }

    fn validate_annotation(&mut self, ann: &Annotation, fn_name: &str) {
        // Extract risk level from first positional DotIdent arg
        let risk_level = ann.args.iter().find_map(|arg| {
            if let ExprKind::DotIdent(name) = &arg.value.kind {
                Some(name.clone())
            } else {
                None
            }
        });

        let level = match risk_level {
            Some(l) => l,
            None => {
                // No risk level specified at all -- treat as unknown
                self.diags.error(
                    "E1400",
                    format!(
                        "@ai_risk_level on '{}' has no risk level specified",
                        fn_name
                    ),
                    ann.span,
                );
                return;
            }
        };

        // E1400: unknown risk level
        if !VALID_RISK_LEVELS.contains(&level.as_str()) {
            self.diags.error(
                "E1400",
                format!(
                    "@ai_risk_level(.{}) is not a valid EU AI Act risk classification",
                    level
                ),
                ann.span,
            );
            return;
        }

        match level.as_str() {
            // E1401: prohibited
            "prohibited" => {
                self.diags.error(
                    "E1401",
                    "EU AI Act prohibits this AI system category; cannot compile".to_string(),
                    ann.span,
                );
            }

            // E1402: high risk requires fields
            "high" => {
                let present_fields: Vec<String> = ann.args.iter()
                    .filter(|arg| {
                        HIGH_RISK_REQUIRED_FIELDS.contains(&arg.name.as_str())
                    })
                    .filter(|arg| {
                        matches!(&arg.value.kind, ExprKind::BoolLit(true))
                    })
                    .map(|arg| arg.name.clone())
                    .collect();

                for required in HIGH_RISK_REQUIRED_FIELDS {
                    if !present_fields.contains(&required.to_string()) {
                        self.diags.error(
                            "E1402",
                            format!(
                                "high-risk AI system missing required `{}` declaration per EU AI Act",
                                required
                            ),
                            ann.span,
                        );
                    }
                }
            }

            // W1400: limited without transparency
            "limited" => {
                let has_transparency = ann.args.iter().any(|arg| {
                    arg.name == "transparency"
                        && matches!(&arg.value.kind, ExprKind::BoolLit(true))
                });
                if !has_transparency {
                    self.diags.warning(
                        "W1400",
                        format!(
                            "@ai_risk_level(.limited) on '{}' without transparency: true -- transparency obligation applies",
                            fn_name
                        ),
                        ann.span,
                    );
                }
            }

            // .minimal -- no additional checks
            "minimal" => {}

            _ => {} // already caught by E1400
        }
    }

    fn check_ai_keyword_warning(&mut self, f: &FnDecl) {
        let name_lower = f.name.to_lowercase();
        for keyword in AI_KEYWORDS {
            if name_lower.contains(keyword) {
                self.diags.warning(
                    "W1401",
                    format!(
                        "function `{}` appears to be an AI system but has no @ai_risk_level classification",
                        f.name
                    ),
                    f.span,
                );
                return; // One warning per function
            }
        }
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_and_check(src: &str) -> Diagnostics {
        let (tokens, _) = crate::lexer::tokenize(src);
        let program = crate::parser::Parser::parse(tokens).expect("parse failed");
        AiActPass::new(&program).check()
    }

    #[test]
    fn test_minimal_no_errors() {
        let src = r#"
@ai_risk_level(.minimal)
fn simple_filter(items: []String) -> []String {
    items
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 0, "minimal should have no errors");
        assert_eq!(diags.warning_count(), 0, "minimal should have no warnings");
    }

    #[test]
    fn test_prohibited_e1401() {
        let src = r#"
@ai_risk_level(.prohibited)
fn social_scoring(data: []String) -> []String {
    data
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 1);
        let err = &diags.items[0];
        assert_eq!(err.code, "E1401");
        assert!(err.msg.contains("prohibits"));
    }

    #[test]
    fn test_high_missing_fields_e1402() {
        let src = r#"
@ai_risk_level(.high)
fn credit_scoring(income: f64) -> f64 {
    income
}
"#;
        let diags = parse_and_check(src);
        let errors: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "E1402")
            .collect();
        assert_eq!(errors.len(), 4, "should have 4 missing field errors");
        assert!(errors[0].msg.contains("human_oversight")
            || errors[0].msg.contains("risk_assessment")
            || errors[0].msg.contains("data_governance")
            || errors[0].msg.contains("transparency"));
    }

    #[test]
    fn test_high_all_fields_no_errors() {
        let src = r#"
@ai_risk_level(.high, human_oversight: true, risk_assessment: true, data_governance: true, transparency: true)
fn credit_scoring(income: f64, history: i32) -> f64 {
    income * 0.5
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 0, "high with all fields should have no errors");
    }

    #[test]
    fn test_limited_no_transparency_w1400() {
        let src = r#"
@ai_risk_level(.limited)
fn chatbot(input: String) -> String {
    input
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 0);
        let warnings: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "W1400")
            .collect();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].msg.contains("transparency"));
    }

    #[test]
    fn test_unknown_risk_level_e1400() {
        let src = r#"
@ai_risk_level(.bogus)
fn some_fn(x: i32) -> i32 {
    x
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 1);
        let err = &diags.items[0];
        assert_eq!(err.code, "E1400");
        assert!(err.msg.contains("bogus"));
    }

    #[test]
    fn test_ai_keyword_warning_w1401() {
        let src = r#"
fn predict_outcome(data: []f64) -> f64 {
    0.0
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 0);
        let warnings: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "W1401")
            .collect();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].msg.contains("predict_outcome"));
    }

    #[test]
    fn test_non_ai_function_no_warning() {
        let src = r#"
fn calculate_sum(a: i32, b: i32) -> i32 {
    a + b
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 0);
        assert_eq!(diags.warning_count(), 0);
    }
}
