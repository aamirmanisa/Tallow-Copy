//! Standard library: `tallow.html` -- HTML parsing with CSS selectors.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `tallow.html.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "parse" => Some(html_parse(args)),
        _ => None,
    }
}

/// Dispatch a method call on HtmlDocument or HtmlElement.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, fields } = object {
        match name.as_str() {
            "HtmlDocument" => {
                let raw = fields
                    .iter()
                    .find(|(k, _)| k == "_raw")
                    .and_then(|(_, v)| match v {
                        Value::String(s) => Some(s.clone()),
                        _ => None,
                    });
                match method {
                    "select" => {
                        if let Some(html_str) = raw {
                            return Some(html_select(&html_str, args));
                        }
                        return Some(Err("HtmlDocument._raw is missing".into()));
                    }
                    "text" => {
                        if let Some(html_str) = raw {
                            return Some(html_text_all(&html_str));
                        }
                        return Some(Err("HtmlDocument._raw is missing".into()));
                    }
                    _ => {
                        // Field accessor fallback
                        for (field_name, field_value) in fields {
                            if field_name == method {
                                return Some(Ok(field_value.clone()));
                            }
                        }
                        return Some(Err(format!("HtmlDocument has no method '{method}'")));
                    }
                }
            }
            "HtmlElement" => {
                let raw = fields
                    .iter()
                    .find(|(k, _)| k == "_raw")
                    .and_then(|(_, v)| match v {
                        Value::String(s) => Some(s.clone()),
                        _ => None,
                    });
                match method {
                    "text" => {
                        if let Some(el_html) = raw {
                            return Some(element_text(&el_html));
                        }
                        // Fallback: return stored text field
                        if let Some((_, v)) = fields.iter().find(|(k, _)| k == "text") {
                            return Some(Ok(v.clone()));
                        }
                        return Some(Ok(Value::String(String::new())));
                    }
                    "attr" => {
                        if let Some(el_html) = raw {
                            return Some(element_attr(&el_html, args));
                        }
                        return Some(Err("HtmlElement._raw is missing".into()));
                    }
                    "html" => {
                        if let Some(el_html) = raw {
                            return Some(element_inner_html(&el_html));
                        }
                        return Some(Err("HtmlElement._raw is missing".into()));
                    }
                    "tag" => {
                        if let Some((_, v)) = fields.iter().find(|(k, _)| k == "tag") {
                            return Some(Ok(v.clone()));
                        }
                        return Some(Ok(Value::String(String::new())));
                    }
                    "classes" => {
                        if let Some(el_html) = raw {
                            return Some(element_classes(&el_html));
                        }
                        return Some(Ok(Value::Array(vec![])));
                    }
                    _ => {
                        // Field accessor fallback
                        for (field_name, field_value) in fields {
                            if field_name == method {
                                return Some(Ok(field_value.clone()));
                            }
                        }
                        return Some(Err(format!("HtmlElement has no method '{method}'")));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

// ── Implementations ──────────────────────────────────────────────────────────

fn html_parse(args: Vec<Value>) -> StdlibResult {
    let html_str = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("html.parse: expected string HTML argument".into()),
    };

    Ok(Value::Struct {
        name: "HtmlDocument".to_string(),
        fields: vec![("_raw".to_string(), Value::String(html_str))],
    })
}

fn html_select(html_str: &str, args: Vec<Value>) -> StdlibResult {
    let selector_str = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("HtmlDocument.select: expected CSS selector string argument".into()),
    };

    let document = scraper::Html::parse_document(html_str);
    let selector = scraper::Selector::parse(&selector_str)
        .map_err(|_| format!("HtmlDocument.select: invalid CSS selector '{selector_str}'"))?;

    let elements: Vec<Value> = document
        .select(&selector)
        .map(|el| {
            let tag = el.value().name().to_string();
            let text: String = el.text().collect::<Vec<_>>().join("");
            let raw_html = el.html();

            Value::Struct {
                name: "HtmlElement".to_string(),
                fields: vec![
                    ("tag".to_string(), Value::String(tag)),
                    ("text".to_string(), Value::String(text)),
                    ("_raw".to_string(), Value::String(raw_html)),
                ],
            }
        })
        .collect();

    Ok(Value::Array(elements))
}

fn html_text_all(html_str: &str) -> StdlibResult {
    let document = scraper::Html::parse_document(html_str);
    let text: String = document.root_element().text().collect::<Vec<_>>().join("");
    Ok(Value::String(text))
}

fn element_text(el_html: &str) -> StdlibResult {
    let fragment = scraper::Html::parse_fragment(el_html);
    let text: String = fragment.root_element().text().collect::<Vec<_>>().join("");
    Ok(Value::String(text))
}

fn element_attr(el_html: &str, args: Vec<Value>) -> StdlibResult {
    let attr_name = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("HtmlElement.attr: expected attribute name string argument".into()),
    };

    let fragment = scraper::Html::parse_fragment(el_html);
    // The fragment wraps in <html>, so we need to find the actual element
    let selector = scraper::Selector::parse("*").unwrap();
    for el in fragment.select(&selector) {
        if let Some(val) = el.value().attr(&attr_name) {
            return Ok(Value::String(val.to_string()));
        }
    }
    Ok(Value::Nil)
}

fn element_inner_html(el_html: &str) -> StdlibResult {
    let fragment = scraper::Html::parse_fragment(el_html);
    let inner: String = fragment.root_element().inner_html();
    Ok(Value::String(inner))
}

fn element_classes(el_html: &str) -> StdlibResult {
    let fragment = scraper::Html::parse_fragment(el_html);
    let selector = scraper::Selector::parse("*").unwrap();
    for el in fragment.select(&selector) {
        let classes: Vec<Value> = el
            .value()
            .classes()
            .map(|c| Value::String(c.to_string()))
            .collect();
        if !classes.is_empty() {
            return Ok(Value::Array(classes));
        }
    }
    Ok(Value::Array(vec![]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_html_parse() {
        let result = html_parse(vec![Value::String(
            "<html><body><p>hello</p></body></html>".into(),
        )]);
        assert!(result.is_ok());
        match result.unwrap() {
            Value::Struct { name, fields } => {
                assert_eq!(name, "HtmlDocument");
                assert!(fields.iter().any(|(k, _)| k == "_raw"));
            }
            _ => panic!("expected Struct"),
        }
    }

    #[test]
    fn test_html_select_by_class() {
        let html = r#"<html><body>
            <div class="price">$10.99</div>
            <div class="price">$20.50</div>
            <div class="other">ignore</div>
        </body></html>"#;

        let result = html_select(html, vec![Value::String(".price".into())]);
        assert!(result.is_ok());
        match result.unwrap() {
            Value::Array(elements) => {
                assert_eq!(elements.len(), 2, "should find 2 .price elements");
            }
            _ => panic!("expected Array"),
        }
    }

    #[test]
    fn test_html_element_text() {
        let html = r#"<html><body><p id="target">Hello World</p></body></html>"#;
        let elements = match html_select(html, vec![Value::String("p".into())]).unwrap() {
            Value::Array(arr) => arr,
            _ => panic!("expected Array"),
        };
        assert!(!elements.is_empty());

        // Call .text() method on the element
        let el = &elements[0];
        let text = dispatch_method(el, "text", vec![]).unwrap().unwrap();
        match text {
            Value::String(s) => assert_eq!(s, "Hello World"),
            _ => panic!("expected String"),
        }
    }

    #[test]
    fn test_html_element_attr() {
        let html = r#"<html><body><a href="https://example.com" class="link">Click</a></body></html>"#;
        let elements = match html_select(html, vec![Value::String("a".into())]).unwrap() {
            Value::Array(arr) => arr,
            _ => panic!("expected Array"),
        };
        assert!(!elements.is_empty());

        let el = &elements[0];
        let href = dispatch_method(el, "attr", vec![Value::String("href".into())])
            .unwrap()
            .unwrap();
        match href {
            Value::String(s) => assert_eq!(s, "https://example.com"),
            _ => panic!("expected String"),
        }
    }

    #[test]
    fn test_html_element_html() {
        let html = r#"<html><body><div id="container"><span>inner</span></div></body></html>"#;
        let elements = match html_select(html, vec![Value::String("#container".into())]).unwrap() {
            Value::Array(arr) => arr,
            _ => panic!("expected Array"),
        };
        assert!(!elements.is_empty());

        let el = &elements[0];
        let inner = dispatch_method(el, "html", vec![]).unwrap().unwrap();
        match inner {
            Value::String(s) => assert!(s.contains("<span>inner</span>"), "inner html: {s}"),
            _ => panic!("expected String"),
        }
    }

    #[test]
    fn test_html_select_empty() {
        let html = "<html><body><p>hello</p></body></html>";
        let result = html_select(html, vec![Value::String(".nonexistent".into())]);
        assert!(result.is_ok());
        match result.unwrap() {
            Value::Array(arr) => assert!(arr.is_empty(), "should return empty array"),
            _ => panic!("expected Array"),
        }
    }

    #[test]
    fn test_html_element_tag() {
        let html = r#"<html><body><h1>Title</h1></body></html>"#;
        let elements = match html_select(html, vec![Value::String("h1".into())]).unwrap() {
            Value::Array(arr) => arr,
            _ => panic!("expected Array"),
        };
        assert!(!elements.is_empty());

        let el = &elements[0];
        let tag = dispatch_method(el, "tag", vec![]).unwrap().unwrap();
        match tag {
            Value::String(s) => assert_eq!(s, "h1"),
            _ => panic!("expected String"),
        }
    }
}
