use gpui::*;
// Text runs use byte offsets; input limits use UTF-16 code units.
pub fn text_run(w: &Window, n: usize) -> TextRun {
    let mut run = w.text_style().to_run(n);
    run.font.family = "Heebo".into();
    run.color = crate::ui::paint(crate::ui::TEXT).into();
    run
}
pub fn preview(source: &str, w: &Window) -> StyledText {
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut rest = source;
    while !rest.is_empty() {
        let hit = ["```", "**", "__", "`", "*"]
            .into_iter()
            .filter_map(|m| rest.find(m).map(|i| (i, m)))
            .min_by_key(|(i, _)| *i);
        let (at, marker) = hit.unwrap_or((rest.len(), ""));
        if at > 0 {
            text.push_str(&rest[..at]);
            runs.push(text_run(w, at));
            rest = &rest[at..];
            continue;
        }
        let after = &rest[marker.len()..];
        let Some(end) = after.find(marker) else {
            text.push_str(marker);
            runs.push(text_run(w, marker.len()));
            rest = after;
            continue;
        };
        let piece = &after[..end];
        if marker == "```" && !text.is_empty() && !text.ends_with('\n') && !piece.starts_with('\n')
        {
            text.push('\n');
            runs.push(text_run(w, 1));
        }
        if !piece.is_empty() {
            let mut run = text_run(w, piece.len());
            match marker {
                "**" => run.font.weight = FontWeight::BOLD,
                "*" => run.font.style = FontStyle::Italic,
                "__" => {
                    run.underline = Some(UnderlineStyle {
                        thickness: px(1.),
                        ..Default::default()
                    })
                }
                _ => {
                    run.font.family = "Consolas".into();
                    run.background_color = Some(crate::ui::paint(crate::ui::FIELD).into());
                }
            }
            text.push_str(piece);
            runs.push(run);
        }
        rest = &after[end + marker.len()..];
        if marker == "```" && !rest.is_empty() && !text.ends_with('\n') && !rest.starts_with('\n') {
            text.push('\n');
            runs.push(text_run(w, 1));
        }
    }
    StyledText::new(text).with_runs(runs)
}
