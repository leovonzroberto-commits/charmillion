//! The gallery of themes: a wallpaper with the colours and the bar that go with it, chosen with one click.
use smooth_core::config::{Config, Control, Mine, Model, Theme};
use smooth_platform::{util, wallpaper};
use std::path::PathBuf;

pub struct Look {
    pub id: &'static str,
    pub name: &'static str,
    pub sub: &'static str,
    pub dark: bool,
    pub accent: &'static str,
    pub tint: f32,
    pub model: Model,
    picture: &'static [u8],
}

macro_rules! looks {
    ($($id:literal, $name:literal, $sub:literal, $dark:literal, $accent:literal, $tint:literal, $model:ident;)+) => {
        &[$(Look { id: $id, name: $name, sub: $sub, dark: $dark, accent: $accent, tint: $tint, model: Model::$model, picture: include_bytes!(concat!("../res/themes/", $id, ".jpg")) }),+]
    };
}

pub const ALL: &[Look] = looks! {
    "classico-dia", "Clássico claro", "Jeito do Windows, com tudo nosso", false, "#0a5bb5", 0.80, Classica;
    "classico-noite", "Clássico escuro", "Jeito do Windows, com tudo nosso", true, "#6cc4ff", 0.74, Classica;
    "liquido", "Líquido", "Tinta que escorre e brilha, maré", true, "#7fe3ff", 0.60, Mare;
    "origami", "Origami", "Papel dobrado em tons claros, fita", false, "#b0416a", 0.76, Fita;
    "fluido", "Fluido", "Cores que se misturam, gotas", true, "#ffb38a", 0.60, Gotas;
    "cristal", "Cristal", "Facetas em violeta, bolhas", true, "#f3b0ff", 0.62, Bolhas;
    "cubos", "Cubos", "Blocos em 3D, trilho", true, "#8fe6cf", 0.64, Trilho;
    "vidro", "Vidro", "Esferas claras, berço", false, "#6a4fc0", 0.72, Berco;
    "feixe", "Feixe", "Luz colorida no preto, contorno", true, "#9ecbff", 0.64, Contorno;
    "relevo", "Relevo", "Linhas de mapa, só letras", true, "#c2f57d", 0.66, Letras;
    "cromo", "Cromo", "Metal líquido, onda", true, "#cfe0ff", 0.66, Onda;
    "grade", "Grade", "Anos 80, cockpit", true, "#7fe9ff", 0.62, Cockpit;
    "cobre", "Cobre", "Anéis de metal, arco", true, "#ffbd8f", 0.66, Arco;
    "matcha", "Matcha", "Verde claro, sobrado", false, "#3b6b2c", 0.76, Sobrado;
    "algodao", "Algodão", "Nuvens suaves, aba", false, "#8c4a72", 0.76, Aba;
    "pontos", "Pontos", "Laranja impresso, degrau", false, "#a2341f", 0.76, Degrau;
    "pomar-dia", "Pomar dia", "Estilo Mac, claro", false, "#0a64d8", 0.62, Pomar;
    "pomar-noite", "Pomar noite", "Estilo Mac, escuro", true, "#6db3ff", 0.50, Pomar;
    "aurora", "Aurora", "Verde e violeta, doca", true, "#8ff0c8", 0.60, Doca;
    "orbita", "Órbita", "Planeta ao amanhecer, aba", true, "#ffb08c", 0.62, Aba;
    "neon", "Neon", "Roxo e rosa, faixa inteira", true, "#ff9ad4", 0.58, Faixa;
    "por-do-sol", "Pôr do sol", "Coral e vinho, doca", true, "#ffc08a", 0.62, Doca;
    "dunas", "Dunas", "Areia ao entardecer, lateral", true, "#ffd3a6", 0.64, Lateral;
    "meia-noite", "Meia-noite", "Preto quase puro, livre", true, "#e9ecf2", 0.66, Livre;
    "nevoa", "Névoa", "Montanhas claras, aba", false, "#2f6480", 0.74, Aba;
    "papel", "Papel", "Creme e terracota, blocos", false, "#a5481f", 0.78, Blocos;
    "lavanda", "Lavanda", "Lilás suave, faixa inteira", false, "#6a4a9c", 0.74, Faixa;
    "seda-noite", "Seda noite", "Grafite e champanhe, degrau", true, "#e8cda6", 0.62, Degrau;
    "seda-dia", "Seda dia", "Claro e suave, canto", false, "#8a5f2a", 0.72, Canto;
    "grafite", "Grafite", "Neutro, só com letras", true, "#d8dce6", 0.66, Letras;
    "esmeralda", "Esmeralda", "Verde profundo, topo", true, "#9fe3bd", 0.62, Topo;
    "oceano", "Oceano", "Azul intenso, moldura", true, "#a8d6ff", 0.62, Moldura;
    "ametista", "Ametista", "Roxo e lilás, bolhas", true, "#e6b8f0", 0.62, Bolhas;
    "rubi", "Rubi", "Vinho e coral, console", true, "#ffb9a8", 0.64, Console;
    "horizonte-noite", "Horizonte noite", "Linha fina, ilha no topo", true, "#ffd9a8", 0.62, Horizonte;
    "horizonte-dia", "Horizonte dia", "Linha fina, tons de areia", true, "#ffd9a8", 0.62, Horizonte;
};

fn dir() -> PathBuf {
    util::data_dir().join("temas")
}
/// Where the pictures of the themes are.
pub fn folder() -> PathBuf {
    dir()
}
impl Look {
    pub fn file(&self) -> PathBuf {
        dir().join(format!("{}.jpg", self.id))
    }
    pub fn apply(&self, c: &mut Config) {
        c.look.gallery = self.id.into();
        c.look.theme = if self.dark { Theme::Dark } else { Theme::Light };
        c.look.accent = self.accent.into();
        c.look.tint = self.tint;
        c.bar.model = self.model;
        // The control centre goes with it, unless another one was chosen.
        c.look.control = match (self.model, c.look.control) {
            (Model::Classica, Control::Classico) => Control::Janela,
            (m, Control::Janela) if m != Model::Classica => Control::Classico,
            (_, k) => k,
        };
    }
    /// Still as it was chosen, and not changed by hand since.
    pub fn on(&self, c: &Config) -> bool {
        c.look.gallery == self.id && c.look.accent == self.accent && c.bar.model == self.model && c.look.theme == if self.dark { Theme::Dark } else { Theme::Light }
    }
}

/// Windows wants the wallpaper as a file. Slow; not for the thread of the interface.
pub fn unpack() {
    let _ = std::fs::create_dir_all(dir());
    for l in ALL {
        let f = l.file();
        if std::fs::metadata(&f).map(|m| m.len()).ok() != Some(l.picture.len() as u64) {
            let _ = std::fs::write(f, l.picture);
        }
    }
}

/// The picture there is now, in a place where it stays.
pub fn picture(at: (i32, i32), copy: &str) -> String {
    match wallpaper::current(at.0, at.1) {
        // Windows overwrites this one with every change, so it takes a copy.
        wallpaper::Picture::File(p) if p.ends_with("TranscodedWallpaper") => {
            let copy = dir().join(copy);
            let _ = std::fs::create_dir_all(dir());
            std::fs::copy(&p, &copy).map(|_| copy.to_string_lossy().into_owned()).unwrap_or(p)
        }
        wallpaper::Picture::File(p) => p,
        wallpaper::Picture::Colour(..) => String::new(),
    }
}
/// What it looks like without a theme, to come back to.
pub fn mine(c: &Config, at: (i32, i32)) -> Mine {
    // The chameleon may have put one there itself.
    let picture = if c.look.camo.scene.is_empty() { picture(at, "meu-fundo.jpg") } else { c.look.camo.before.clone() };
    Mine { kept: true, wallpaper: picture, theme: c.look.theme, accent: c.look.accent.clone(), tint: c.look.tint, model: c.bar.model }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_is_complete_and_knows_when_it_is_on() {
        for (n, l) in ALL.iter().enumerate() {
            assert!(l.picture.starts_with(&[0xff, 0xd8]), "{}", l.id);
            assert!(smooth_core::color::Color::parse(l.accent).is_some(), "{}", l.id);
            let mut c = Config::default();
            l.apply(&mut c);
            c.repair();
            assert!(ALL.iter().enumerate().all(|(m, o)| o.on(&c) == (m == n)), "{}", l.id);
        }
    }
}
