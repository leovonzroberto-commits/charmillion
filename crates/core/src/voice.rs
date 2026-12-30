//! What a spoken sentence asks for. Plain rules, in Portuguese: what they do not know becomes a search.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Open(String),
    Close(String),
    Find(String),
    Web(String),
    /// Louder or quieter.
    Volume(bool),
    Mute,
    /// Play or pause.
    Play,
    Next,
    Previous,
    Desktop,
    Themes,
    Files,
    Widgets,
    Ai,
    ClearNotes,
    Shot,
    /// To look for something, but not what.
    Ask,
    Nothing,
}

/// Lower case and without accents, so that "Área" and "area" are the same.
pub fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' => 'e',
            'í' | 'î' => 'i',
            'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}
/// Drop the first of these words that the sentence begins with, as often as there is one.
fn without<'a>(mut words: &'a [&'a str], fill: &[&str]) -> &'a [&'a str] {
    while words.first().is_some_and(|w| fill.contains(&plain(w).as_str())) {
        words = &words[1..];
    }
    words
}

/// What is looked for in a search that was spoken or typed like an order: "abrir chrome" is about Chrome.
pub fn subject(query: &str) -> String {
    const VERBS: [&str; 14] = ["abrir", "abra", "abre", "iniciar", "procurar", "procure", "procura", "achar", "buscar", "busca", "encontrar", "onde", "cade", "charmillion"];
    let first = query.split_whitespace().next().map(plain).unwrap_or_default();
    match understand(query) {
        Order::Open(x) | Order::Find(x) if VERBS.contains(&first.as_str()) && query.split_whitespace().count() > 1 => x,
        _ => query.to_string(),
    }
}

pub fn understand(said: &str) -> Order {
    let clean: String = said.chars().map(|c| if matches!(c, ',' | '!' | '?' | ';') { ' ' } else { c }).collect();
    let clean = clean.trim().trim_end_matches('.');
    let words: Vec<&str> = clean.split_whitespace().collect();
    let words = without(&words, &["charmillion", "chamillion", "camaleao", "horizonte", "ei", "oi", "ola", "por", "favor", "pode", "quero", "queria", "voce", "me"]);
    if words.is_empty() {
        return Order::Nothing;
    }
    let all = plain(&words.join(" "));
    let has = |w: &str| all.split(' ').any(|x| x == w);
    // Whole commands first: "abrir temas" is about the gallery, not a program of that name.
    if has("notificacoes") && ["limpar", "limpa", "apagar", "apaga", "excluir", "tirar"].iter().any(|w| has(w)) {
        return Order::ClearNotes;
    }
    if all.contains("area de trabalho") {
        return Order::Desktop;
    }
    if has("limites") || all.contains("limite da ia") || all.contains("limite de ia") {
        return Order::Ai;
    }
    if has("volume") || has("som") {
        let any = |v: &[&str]| v.iter().any(|w| has(w));
        if any(&["aumentar", "aumenta", "aumente", "subir", "mais", "sobe"]) {
            return Order::Volume(true);
        }
        if any(&["diminuir", "diminui", "abaixar", "abaixa", "baixar", "baixa", "menos"]) {
            return Order::Volume(false);
        }
        if any(&["tirar", "tira", "cortar", "desligar", "desliga", "mudo", "sem"]) {
            return Order::Mute;
        }
    }
    if words.len() <= 3 {
        for (what, o) in [("proxima", Order::Next), ("pular", Order::Next), ("anterior", Order::Previous), ("pausar", Order::Play), ("pausa", Order::Play), ("continuar", Order::Play), ("temas", Order::Themes), ("widgets", Order::Widgets), ("arquivos", Order::Files), ("print", Order::Shot), ("mudo", Order::Mute)] {
            if has(what) {
                return o;
            }
        }
    }
    let rest = |fill: &[&str]| without(&words[1..], fill).join(" ");
    let small = ["o", "a", "os", "as", "um", "uma", "meu", "minha", "meus", "minhas", "app", "aplicativo", "programa", "por", "pelo", "pela", "arquivo", "pasta", "de", "do", "da"];
    let (o, what): (fn(String) -> Order, String) = match plain(words[0]).as_str() {
        "abrir" | "abra" | "abre" | "iniciar" | "inicia" | "entrar" | "entra" => (Order::Open, rest(&["no", "na", "o", "a", "os", "as", "um", "uma", "meu", "minha", "app", "aplicativo", "programa", "pasta", "de", "do", "da"])),
        "fechar" | "feche" | "fecha" => (Order::Close, rest(&small)),
        "pesquisar" | "pesquise" | "pesquisa" => (Order::Web, rest(&["na", "no", "internet", "google", "web", "por", "sobre"])),
        "procurar" | "procure" | "procura" | "achar" | "ache" | "acha" | "buscar" | "busque" | "busca" | "encontrar" | "encontre" | "encontra" | "mostrar" | "mostre" | "mostra" | "cade" => (Order::Find, rest(&small)),
        "onde" => (Order::Find, without(&words[1..], &["esta", "estao", "ta", "fica", "ficou", "o", "a", "os", "as", "meu", "minha", "arquivo", "pasta"]).join(" ")),
        _ => (Order::Find, words.join(" ")),
    };
    if what.is_empty() && matches!(o(String::new()), Order::Find(_)) {
        Order::Ask
    } else if what.is_empty() {
        Order::Nothing
    } else {
        o(what)
    }
}

/// What people call an app: its name, and the same without the maker in front and whatever is in brackets or a version behind it.
pub fn spoken(name: &str) -> Vec<String> {
    const MAKERS: [&str; 8] = ["google", "microsoft", "adobe", "mozilla", "autodesk", "corel", "apple", "windows"];
    let bare: String = name.split(['(', '[']).next().unwrap_or("").chars().map(|c| if c.is_alphanumeric() || c == '.' || c == '-' { c } else { ' ' }).collect();
    let mut w: Vec<&str> = bare.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).collect();
    while w.len() > 1 && w.last().is_some_and(|l| l.chars().all(|c| c.is_ascii_digit() || c == '.')) {
        w.pop();
    }
    let mut v = vec![w.join(" ")];
    if w.len() > 1 && MAKERS.contains(&plain(w[0]).as_str()) {
        v.push(w[1..].join(" "));
    }
    v.retain(|s| !s.is_empty());
    v
}
/// The shortest of these, for where there is little room.
pub fn short(name: &str) -> String {
    spoken(name).pop().unwrap_or_else(|| name.into())
}
/// Every sentence the listener on this computer is to know: how people ask for these names, and at most this many.
pub fn sentences<'a>(names: impl Iterator<Item = &'a str>, most: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut v = vec![];
    for n in names.flat_map(spoken) {
        if v.len() + 4 > most || !seen.insert(plain(&n)) {
            continue;
        }
        v.extend([format!("abrir {n}"), format!("abre {n}"), format!("abrir o {n}"), format!("fechar {n}")]);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apps_go_by_their_short_name() {
        assert_eq!(spoken("Google Chrome"), ["Google Chrome", "Chrome"]);
        assert_eq!(spoken("Microsoft 365 (Office)"), ["Microsoft"]);
        assert_eq!(spoken("Adobe Photoshop 2025"), ["Adobe Photoshop", "Photoshop"]);
        assert_eq!(spoken("Busca XML — Buscador"), ["Busca XML Buscador"]);
        assert_eq!((short("Outlook (classic)"), short("Google Chrome"), short("WPS Office")), ("Outlook".into(), "Chrome".into(), "WPS Office".into()));
        let s = sentences(["Google Chrome", "Chrome", "Excel"].into_iter(), 100);
        assert_eq!(s.len(), 12);
        assert!(s.contains(&"abre Chrome".to_string()) && sentences(["A", "B"].into_iter(), 5).len() == 4);
    }
    #[test]
    fn a_search_may_be_an_order() {
        assert_eq!(subject("abrir Google Chrome"), "Google Chrome");
        for s in ["2,5 * 3", "abrir", "quero 10% de 50", "chrome", "nota, fiscal"] {
            assert_eq!(subject(s), s);
        }
    }
    #[test]
    fn sentences_become_orders() {
        let u = understand;
        assert_eq!(u("Abrir o Google Chrome."), Order::Open("Google Chrome".into()));
        assert_eq!(u("Charmillion, por favor, abre o WhatsApp"), Order::Open("WhatsApp".into()));
        assert_eq!(u("fechar Spotify"), Order::Close("Spotify".into()));
        assert_eq!(u("Procurar contrato de aluguel"), Order::Find("contrato de aluguel".into()));
        assert_eq!(u("Onde está o arquivo orçamento 2026?"), Order::Find("orçamento 2026".into()));
        assert_eq!(u("Pesquisar na internet sobre carros elétricos"), Order::Web("carros elétricos".into()));
        assert_eq!(u("aumentar o volume"), Order::Volume(true));
        assert_eq!(u("Abaixa o som"), Order::Volume(false));
        assert_eq!(u("Limpar as notificações"), Order::ClearNotes);
        assert_eq!(u("mostrar a área de trabalho"), Order::Desktop);
        assert_eq!(u("próxima música"), Order::Next);
        assert_eq!(u("abrir temas"), Order::Themes);
        assert_eq!(u("abrir arquivos"), Order::Files);
        assert_eq!(u("quais os limites do Claude"), Order::Ai);
        assert_eq!(u("nota fiscal março"), Order::Find("nota fiscal março".into()));
        assert_eq!(u("  "), Order::Nothing);
        assert_eq!(u("abrir"), Order::Nothing);
        assert_eq!(u("procurar arquivo"), Order::Ask);
        assert_eq!(u("Procurar"), Order::Ask);
        // Nothing that ends the session is done by ear alone.
        assert_eq!(u("desligar o computador"), Order::Find("desligar o computador".into()));
    }
}
