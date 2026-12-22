use eframe::egui::{self, Align2, Color32, FontId, Pos2, Sense, Vec2};
use unicode_bidi::BidiInfo;

pub fn contains_rtl(text: &str) -> bool {
    text.chars()
        .any(|c| ('\u{0590}'..='\u{08FF}').contains(&c))
}

pub fn show(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    sense: Sense,
) -> egui::Response {
    if !contains_rtl(text) {
        return ui.add(
            egui::Label::new(egui::RichText::new(text).font(font).color(color))
                .sense(sense)
                .wrap(),
        );
    }

    let max_width = ui.available_width().max(32.0);
    let lines = wrap_lines(ui, text, &font, color, max_width);
    let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font)).max(18.0);
    let height = (lines.len() as f32 * line_height).max(line_height);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(max_width, height), sense);
    let painter = ui.painter().with_clip_rect(rect);
    for (index, line) in lines.iter().enumerate() {
        let y = rect.top() + index as f32 * line_height;
        paint_line(&painter, ui, line, &font, color, rect.right(), y);
    }
    response
}

fn wrap_lines(
    ui: &egui::Ui,
    text: &str,
    font: &FontId,
    color: Color32,
    max_width: f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            let width = measure(ui, &candidate, font, color);
            if width <= max_width || current.is_empty() {
                current = candidate;
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn paint_line(
    painter: &egui::Painter,
    ui: &egui::Ui,
    line: &str,
    font: &FontId,
    color: Color32,
    right: f32,
    y: f32,
) {
    let pieces = display_pieces(line);
    let space = measure(ui, " ", font, color);
    let widths: Vec<f32> = pieces
        .iter()
        .map(|piece| measure(ui, piece, font, color))
        .collect();
    let gaps = space * widths.len().saturating_sub(1) as f32;
    let total: f32 = widths.iter().sum::<f32>() + gaps;
    let mut x = right - total;
    for (piece, width) in pieces.iter().zip(widths) {
        let galley = ui.fonts_mut(|fonts| fonts.layout_no_wrap(piece.clone(), font.clone(), color));
        painter.galley(Pos2::new(x, y), galley, color);
        x += width + space;
    }
}

fn display_pieces(line: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    for run in visual_runs(line) {
        if contains_rtl(&run) {
            pieces.extend(run.split_whitespace().rev().map(str::to_string));
        } else if !run.is_empty() {
            pieces.push(run);
        }
    }
    if pieces.is_empty() {
        pieces.push(line.to_string());
    }
    pieces
}

fn measure(ui: &egui::Ui, text: &str, font: &FontId, color: Color32) -> f32 {
    ui.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), color).size().x)
}

pub fn paint_preview(
    painter: &egui::Painter,
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    rect: egui::Rect,
) {
    if !contains_rtl(text) {
        painter.text(rect.left_top(), Align2::LEFT_TOP, text, font, color);
        return;
    }
    let pieces = display_pieces(text);
    let space = measure(ui, " ", &font, color);
    let widths: Vec<f32> = pieces
        .iter()
        .map(|piece| measure(ui, piece, &font, color))
        .collect();
    let gaps = space * widths.len().saturating_sub(1) as f32;
    let total: f32 = widths.iter().sum::<f32>() + gaps;
    let mut x = rect.right() - total;
    for (piece, width) in pieces.iter().zip(widths) {
        let galley = ui.fonts_mut(|fonts| fonts.layout_no_wrap(piece.clone(), font.clone(), color));
        painter.galley(Pos2::new(x, rect.top()), galley, color);
        x += width + space;
    }
}

pub fn visual_runs(text: &str) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    let bidi = BidiInfo::new(text, None);
    let Some(para) = bidi.paragraphs.first() else {
        return vec![text.to_string()];
    };
    let line = para.range.clone();
    let (_levels, runs) = bidi.visual_runs(para, line);
    let mut out = Vec::new();
    for run in runs {
        let slice = text.get(run).unwrap_or("");
        if !slice.is_empty() {
            out.push(slice.to_string());
        }
    }
    if out.is_empty() {
        out.push(text.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_words_are_painted_from_the_right() {
        let pieces = display_pieces("السلام عليكم");
        assert_eq!(pieces.first().map(String::as_str), Some("عليكم"));
        assert_eq!(pieces.last().map(String::as_str), Some("السلام"));
    }
}
