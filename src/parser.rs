use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

pub fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut pos = 0;
    for word in text.split_word_bounds() {
        if word.trim().is_empty() {
            pos += word.len();
            continue;
        }
        tokens.push(Token {
            text: word.to_string(),
            start: pos,
            end: pos + word.len(),
        });
        pos += word.len();
    }
    Ok(tokens)
}

pub fn build_span_tree(tokens: &[Token]) -> Result<(), String> {
    // Phase 1: flat span tree - one node per token
    // Phase 2+: nested hierarchy for entities
    let _ = tokens;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_simple() {
        let result = tokenize("Hello world").unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].text, "Hello");
        assert_eq!(result[0].start, 0);
        assert_eq!(result[0].end, 5);
        assert_eq!(result[1].text, "world");
        assert_eq!(result[1].start, 6);
        assert_eq!(result[1].end, 11);
    }

    #[test]
    fn test_build_span_tree_simple() {
        let tokens = vec![
            Token {
                text: "Hello".into(),
                start: 0,
                end: 5,
            },
            Token {
                text: "world".into(),
                start: 6,
                end: 11,
            },
        ];
        let result = build_span_tree(&tokens);
        assert!(result.is_ok());
    }
}
