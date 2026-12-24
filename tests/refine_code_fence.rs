//! Code that holds fences of its own survives `refine` as one block.
#![cfg(feature = "refine")]

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

fn code_blocks(markdown: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut inside = false;
    for event in Parser::new(markdown) {
        match event {
            Event::Start(Tag::CodeBlock(_)) => {
                inside = true;
                blocks.push(String::new());
            }
            Event::End(TagEnd::CodeBlock) => inside = false,
            Event::Text(text) if inside => blocks.last_mut().unwrap().push_str(&text),
            _ => {}
        }
    }
    blocks
}

#[test]
fn code_holding_a_fence_of_any_length_stays_one_block() {
    for inner in 3..=6 {
        let run = "`".repeat(inner);
        let fence = "`".repeat(inner + 1);
        let code = format!("{run}\n| a | b |\n| 1 | 2 |\n{run}\n");
        let input = format!("Before.\n\n{fence}\n{code}{fence}\n\nAfter.\n");
        let output = unparser_shared::refine::refine(
            &input,
            &unparser_shared::refine::RefineOptions::default(),
        );
        assert_eq!(code_blocks(&output), [code], "fence of {inner}: {output}");
        assert!(output.trim_end().ends_with("After."), "{output}");
    }
}
