//! Texts with a short name: written down on their page, and typed for the user wherever the name is typed.
use crate::app::App;
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Text;
use smooth_core::edit::TextBox;
use smooth_core::stash::StashKind;
use smooth_core::typed::{fill, name};
use smooth_platform::{keys, util};

/// A field has one line, so the end of one is written as `\n` there.
fn flat(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\\n")
}
fn lines(s: &str) -> String {
    s.replace("\\n", "\n")
}

impl App {
    /// `;pix` was typed, and all but its last letter is on the screen.
    pub fn expand(&mut self, n: usize, shown: usize) {
        let Some(t) = self.st.cfg.texts.get(n) else { return };
        let text = fill(&t.text, self.st.now);
        util::thread("text", move || keys::write(shown, &text));
    }
    fn draft_short(&mut self, a: &str, b: &str) {
        self.set_field(None);
        self.st.drafts.insert(Field::ShortName, TextBox::new(a));
        self.st.drafts.insert(Field::ShortText, TextBox::new(b));
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    pub fn short_save(&mut self) {
        let (n, t) = (name(self.st.draft(Field::ShortName)), lines(self.st.draft(Field::ShortText).trim()));
        if n.is_empty() || t.is_empty() {
            return self.say("Falta um pedaço", if n.is_empty() { "Escreva o atalho, como pix" } else { "Escreva o texto que vai aparecer" });
        }
        let at = self.st.short.filter(|i| *i < self.st.cfg.texts.len());
        if self.st.cfg.texts.iter().enumerate().any(|(i, x)| x.name == n && Some(i) != at) {
            return self.say("Esse atalho já existe", &format!("Escolha outro nome para ;{n}"));
        }
        let new = Text { name: n.clone(), text: t };
        self.set(|c| match at {
            Some(i) => c.texts[i] = new,
            None => c.texts.push(new),
        });
        self.st.short = None;
        self.draft_short("", "");
        self.take_over();
        self.say("Texto salvo", &format!("Digite ;{n} em qualquer lugar"));
    }
    pub fn short_edit(&mut self, n: usize) {
        let Some(t) = self.st.cfg.texts.get(n).cloned() else { return };
        self.st.short = Some(n);
        self.draft_short(&t.name, &flat(&t.text));
    }
    pub fn short_drop(&mut self, n: usize) {
        self.set(|c| {
            if n < c.texts.len() {
                c.texts.remove(n);
            }
        });
        self.st.short = None;
        self.draft_short("", "");
        self.take_over();
    }
    pub fn short_paste(&mut self) {
        let copied = match smooth_platform::clipboard::read(self.link_host()) {
            Some(smooth_platform::clipboard::Clip::Text(t)) => Some(t),
            _ => None,
        }
        .or_else(|| {
            self.st.stash.items.iter().find_map(|i| match &i.kind {
                StashKind::Text(t) => Some(t.clone()),
                _ => None,
            })
        });
        let Some(t) = copied.filter(|t| !t.trim().is_empty()) else { return self.say("Nenhum texto copiado", "Copie um texto e tente de novo") };
        let t: String = t.trim().chars().take(4000).collect();
        let a = self.st.draft(Field::ShortName).to_string();
        self.draft_short(&a, &flat(&t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_survive_the_field() {
        assert_eq!(flat("a\r\nb\nc"), "a\\nb\\nc");
        assert_eq!(lines(&flat("a\nb")), "a\nb");
    }
}
