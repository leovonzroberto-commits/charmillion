//! Widgets the user makes: chosen from a library, then given a name, a colour and a size of their own.
use crate::date::Date;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Ponteiros,
    Calendario,
    Contagem,
    Recado,
    Foto,
    Foco,
    Meta,
    Agua,
    Frase,
    Progresso,
    Bateria,
    Site,
    Digital,
    Mundo,
    Clima,
    Sol,
    Lua,
    Habito,
    Desempenho,
    Cofre,
    Sorteio,
    Expediente,
    Vinil,
    Cotacao,
}
impl Kind {
    pub const ALL: [Kind; 24] = [Kind::Digital, Kind::Ponteiros, Kind::Clima, Kind::Cotacao, Kind::Mundo, Kind::Calendario, Kind::Habito, Kind::Expediente, Kind::Cofre, Kind::Meta, Kind::Vinil, Kind::Desempenho, Kind::Sol, Kind::Lua, Kind::Contagem, Kind::Foco, Kind::Agua, Kind::Recado, Kind::Foto, Kind::Frase, Kind::Progresso, Kind::Bateria, Kind::Sorteio, Kind::Site];
    pub fn title(self) -> &'static str {
        match self {
            Kind::Ponteiros => "Ponteiros",
            Kind::Calendario => "Calendário",
            Kind::Contagem => "Contagem",
            Kind::Recado => "Recado",
            Kind::Foto => "Foto",
            Kind::Foco => "Foco",
            Kind::Meta => "Meta",
            Kind::Agua => "Água",
            Kind::Frase => "Frase do dia",
            Kind::Progresso => "Progresso",
            Kind::Bateria => "Bateria",
            Kind::Site => "Site",
            Kind::Digital => "Relógio digital",
            Kind::Mundo => "Relógio mundial",
            Kind::Clima => "Clima",
            Kind::Sol => "Sol",
            Kind::Lua => "Lua",
            Kind::Habito => "Hábito",
            Kind::Desempenho => "Desempenho",
            Kind::Cofre => "Cofrinho",
            Kind::Sorteio => "Sorteio",
            Kind::Expediente => "Expediente",
            Kind::Vinil => "Vinil",
            Kind::Cotacao => "Cotação",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Kind::Ponteiros => "Relógio clássico",
            Kind::Calendario => "O mês inteiro",
            Kind::Contagem => "Dias até uma data",
            Kind::Recado => "Um texto seu",
            Kind::Foto => "Uma imagem sua",
            Kind::Foco => "Tempo sem distração",
            Kind::Meta => "Some até o objetivo",
            Kind::Agua => "Copos por dia",
            Kind::Frase => "Uma nova a cada dia",
            Kind::Progresso => "Dia, mês e ano",
            Kind::Bateria => "Quanto resta",
            Kind::Site => "Abre com um clique",
            Kind::Digital => "As horas em cartões",
            Kind::Mundo => "A hora em outras cidades",
            Kind::Clima => "Com o céu de agora",
            Kind::Sol => "Nascer e pôr do sol",
            Kind::Lua => "A fase de hoje",
            Kind::Habito => "Um quadrinho por dia",
            Kind::Desempenho => "O processador ao vivo",
            Kind::Cofre => "Guarde até o objetivo",
            Kind::Sorteio => "Dado ou cara e coroa",
            Kind::Expediente => "Quanto falta para sair",
            Kind::Vinil => "A música como um disco",
            Kind::Cotacao => "Dólar, euro e bitcoin",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Pequeno,
    #[default]
    Largo,
    Grande,
}
impl Size {
    pub fn units(self) -> (f32, f32) {
        match self {
            Size::Pequeno => (144.0, 144.0),
            Size::Largo => (300.0, 144.0),
            Size::Grande => (300.0, 300.0),
        }
    }
}
/// What it is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ground {
    #[default]
    Vidro,
    Cor,
    Brilho,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub id: u32,
    pub kind: Kind,
    pub size: Size,
    pub ground: Ground,
    /// 0: the colour of the theme.
    pub tint: u8,
    pub name: String,
    /// The note, the address or the path of the picture.
    pub text: String,
    /// The day that is counted to.
    pub date: String,
    pub count: i64,
    pub goal: i64,
    /// The day `count` belongs to, where it starts over every day.
    pub day: String,
    /// The days a habit was kept.
    pub marks: Vec<i64>,
    pub at: Option<(f32, f32)>,
}
impl Own {
    /// As it comes out of the library.
    pub fn new(id: u32, kind: Kind, today: Date) -> Own {
        let (name, text, goal, size, tint) = match kind {
            Kind::Ponteiros => ("", "", 0, Size::Pequeno, 0),
            Kind::Calendario => ("", "", 0, Size::Largo, 0),
            Kind::Contagem => ("Ano novo", "", 0, Size::Pequeno, 6),
            Kind::Recado => ("Recado", "Escreva aqui o que não pode esquecer", 0, Size::Largo, 1),
            Kind::Foto => ("", "", 0, Size::Largo, 0),
            Kind::Foco => ("Foco", "", 25, Size::Pequeno, 7),
            Kind::Meta => ("Vendas do mês", "", 20, Size::Largo, 5),
            Kind::Agua => ("Água", "", 8, Size::Pequeno, 8),
            Kind::Frase => ("", "", 0, Size::Largo, 0),
            Kind::Progresso => ("", "", 0, Size::Largo, 0),
            Kind::Bateria => ("", "", 0, Size::Pequeno, 5),
            Kind::Site => ("Mercado Livre", "mercadolivre.com.br", 0, Size::Pequeno, 1),
            Kind::Digital => ("", "", 0, Size::Largo, 0),
            Kind::Mundo => ("", "Nova York, Lisboa, Tóquio", 0, Size::Largo, 3),
            Kind::Clima => ("", "", 0, Size::Largo, 0),
            Kind::Sol => ("", "", 0, Size::Largo, 1),
            Kind::Lua => ("", "", 0, Size::Pequeno, 0),
            Kind::Habito => ("Treino", "", 0, Size::Largo, 5),
            Kind::Desempenho => ("", "", 0, Size::Largo, 2),
            Kind::Cofre => ("Cofrinho", "", 1000, Size::Largo, 4),
            Kind::Sorteio => ("", "", 6, Size::Pequeno, 7),
            Kind::Expediente => ("Expediente", "08:00-18:00", 0, Size::Largo, 6),
            Kind::Vinil => ("", "", 0, Size::Largo, 4),
            Kind::Cotacao => ("", "Dólar, Euro", 0, Size::Largo, 5),
        };
        let date = if kind == Kind::Contagem { show(Date::new(today.y + 1, 1, 1)) } else { String::new() };
        Own { id, kind, size, tint, name: name.into(), text: text.into(), goal, date, ..Default::default() }
    }
    /// What counts today: water starts over every morning.
    pub fn counted(&self, today: Date) -> i64 {
        if self.kind == Kind::Agua && self.day != today.key() { 0 } else { self.count }
    }
    pub fn bump(&mut self, by: i64, today: Date) {
        let most = if self.kind == Kind::Agua { 30 } else { 1_000_000_000 };
        self.count = (self.counted(today) + by).clamp(0, most);
        self.day = today.key();
    }
    /// Today was a good day, or it was not after all.
    pub fn mark(&mut self, today: Date) {
        let d = today.days();
        match self.marks.iter().position(|m| *m == d) {
            Some(i) => {
                self.marks.remove(i);
            }
            None => self.marks.push(d),
        }
        self.marks.sort_unstable();
        self.marks.dedup();
        // A year and a bit is more than anybody sees.
        let old = self.marks.len().saturating_sub(400);
        self.marks.drain(..old);
    }
    /// Days in a row until today, or until yesterday as long as today may still come.
    pub fn streak(&self, today: Date) -> i64 {
        let on = |d: i64| self.marks.contains(&d);
        let end = if on(today.days()) { today.days() } else { today.days() - 1 };
        (0..).take_while(|n| on(end - n)).count() as i64
    }
    pub fn part(&self, today: Date) -> f32 {
        if self.goal < 1 { 0.0 } else { (self.counted(today) as f32 / self.goal as f32).clamp(0.0, 1.0) }
    }
    /// Days until its date; negative when that is over.
    pub fn days(&self, today: Date) -> Option<i64> {
        read(&self.date, today).map(|d| d.days() - today.days())
    }
    /// The address with everything a browser needs. Only pages of the web.
    pub fn address(&self) -> Option<String> {
        let t = self.text.trim();
        let rest = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")).unwrap_or(t);
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let fine = host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !rest.contains(|c: char| c.is_whitespace() || c == '\\' || c == '"') && !host.contains('@');
        fine.then(|| if t.starts_with("http") && t.contains("://") { t.to_string() } else { format!("https://{t}") })
    }
    pub fn host(&self) -> String {
        let t = self.text.trim();
        t.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").split('/').next().unwrap_or("").to_string()
    }
}

pub fn show(d: Date) -> String {
    format!("{:02}/{:02}/{}", d.d, d.m, d.y)
}
/// "25/12/2027", "25/12" or "25-12-27". Without a year it is the next time that day comes.
pub fn read(s: &str, today: Date) -> Option<Date> {
    let v: Vec<i32> = s.trim().split(['/', '-', '.']).map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    let (d, m) = (*v.first()?, *v.get(1)?);
    if v.len() > 3 || !(1..=12).contains(&m) {
        return None;
    }
    let make = |y: i32| Some(Date::new(y, m as u8, 1)).filter(|f| (1..=f.month_len() as i32).contains(&d)).map(|_| Date::new(y, m as u8, d as u8));
    match v.get(2) {
        Some(y) if (0..100).contains(y) => make(2000 + y),
        Some(y) if (1900..3000).contains(y) => make(*y),
        Some(_) => None,
        None => make(today.y).filter(|x| x.days() >= today.days()).or_else(|| (1..=8).find_map(|n| make(today.y + n))),
    }
}

/// How much of the day, the month and the year is over.
pub fn passed(now: i64) -> [f32; 3] {
    let t = Date::of(now);
    let day = now.rem_euclid(86400) as f32 / 86400.0;
    let first = Date::new(t.y, 1, 1).days();
    let year = (Date::new(t.y + 1, 1, 1).days() - first) as f32;
    [day, (t.d as f32 - 1.0 + day) / t.month_len() as f32, ((t.days() - first) as f32 + day) / year]
}

const PHRASES: [&str; 31] = [
    "Comece pequeno, mas comece hoje.",
    "Feito e melhorado vence perfeito e parado.",
    "Cada cliente bem atendido traz o próximo.",
    "Disciplina é lembrar do que você quer de verdade.",
    "O que é medido pode melhorar.",
    "Um passo por dia ainda é longe no fim do ano.",
    "Resolva primeiro o que você está evitando.",
    "Problema bem explicado já está meio resolvido.",
    "Aprender devagar ainda é aprender.",
    "Quem cuida dos detalhes é lembrado por eles.",
    "Descansar também faz parte do trabalho.",
    "Troque a pressa por constância.",
    "Pergunte mais. Suponha menos.",
    "Hoje é um bom dia para terminar algo.",
    "Coragem é agir com o frio na barriga junto.",
    "Simplifique até caber em uma frase.",
    "Confiança se constrói cumprindo o combinado.",
    "Erre cedo, corrija rápido, siga em frente.",
    "Uma coisa de cada vez, com atenção inteira.",
    "O começo parece bagunça. Continue.",
    "Seu ritmo não precisa ser o dos outros.",
    "Ideia boa é a que saiu do papel.",
    "Organize a mesa e a cabeça acompanha.",
    "Dizer não abre espaço para o que importa.",
    "Capriche até no que ninguém vai ver.",
    "Um dia ruim não desfaz um ano bom.",
    "Ouça o cliente antes de oferecer.",
    "O melhor plano é o que você consegue seguir.",
    "Celebre as vitórias pequenas.",
    "Quem planta todo dia sempre tem o que colher.",
    "Faça hoje o que o você de amanhã agradece.",
];
/// Another one every day, and with every click.
pub fn phrase(today: Date, more: i64) -> &'static str {
    PHRASES[(today.days() + more).rem_euclid(PHRASES.len() as i64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn day() -> Date {
        Date::new(2026, 12, 29)
    }
    #[test]
    fn dates_as_people_write_them() {
        let r = |s: &str| read(s, day()).map(show);
        assert_eq!(r("25/12/2027"), Some("25/12/2027".into()));
        assert_eq!(r(" 1-3-27 "), Some("01/03/2027".into()));
        assert_eq!(r("30/12"), Some("30/12/2026".into()));
        assert_eq!(r("25/12"), Some("25/12/2027".into()));
        assert_eq!(r("29/2"), Some("29/02/2028".into()));
        for bad in ["", "31/4/2027", "natal", "1/13", "0/5", "1/2/3/4", "300/300/300"] {
            assert_eq!(r(bad), None, "{bad}");
        }
    }
    #[test]
    fn water_starts_over() {
        let mut o = Own::new(1, Kind::Agua, day());
        o.bump(1, day());
        o.bump(1, day());
        assert_eq!((o.counted(day()), o.part(day())), (2, 0.25));
        assert_eq!(o.counted(day().add(1)), 0);
        o.bump(1, day().add(1));
        assert_eq!(o.counted(day().add(1)), 1);
        let mut m = Own::new(2, Kind::Meta, day());
        m.bump(3, day());
        m.bump(-9, day().add(1));
        assert_eq!(m.counted(day()), 0);
        m.goal = 0;
        assert_eq!(m.part(day()), 0.0);
    }
    #[test]
    fn habits_add_up() {
        let mut o = Own::new(1, Kind::Habito, day());
        for n in [-3, -2, -1] {
            o.mark(day().add(n));
        }
        assert_eq!(o.streak(day()), 3);
        o.mark(day());
        assert_eq!(o.streak(day()), 4);
        o.mark(day());
        assert_eq!((o.streak(day()), o.streak(day().add(2))), (3, 0));
        (0..900).for_each(|n| o.mark(day().add(n)));
        assert_eq!(o.marks.len(), 400);
    }
    #[test]
    fn only_pages_are_opened() {
        let a = |s: &str| Own { text: s.into(), ..Default::default() }.address();
        assert_eq!(a("mercadolivre.com.br"), Some("https://mercadolivre.com.br".into()));
        assert_eq!(a("http://192.168.0.1/x"), Some("http://192.168.0.1/x".into()));
        for bad in ["", "calc", "C:\\x.exe", "file:///c:/x.exe", "ms-settings:x.y z", "a@b.c", "javascript:alert(1)"] {
            assert_eq!(a(bad), None, "{bad}");
        }
    }
    #[test]
    fn everything_new_is_sound() {
        for (n, k) in Kind::ALL.into_iter().enumerate() {
            let o = Own::new(n as u32, k, day());
            assert!(!k.title().is_empty() && !k.about().is_empty() && o.kind == k);
            let s = toml::to_string(&o).unwrap();
            assert_eq!(toml::from_str::<Own>(&s).unwrap(), o);
        }
        assert_eq!(Own::new(1, Kind::Contagem, day()).days(day()), Some(3));
        assert!(passed(day().at(720)).iter().all(|p| (0.0..=1.0).contains(p)));
        assert_ne!(phrase(day(), 0), phrase(day(), 1));
        assert!(!phrase(day(), -5000).is_empty());
    }
}
