//! Plataformas educacionais da SEDUC e para quem elas servem (pedido do Rafael, 27/11/2026: "o Ordoc deve saber pelas
//! minhas aulas atribuídas quais plataformas eu não preciso usar, mas ainda assim podem ser acessadas").
//!
//! Fonte: SEDUC-SP, "Plataformas Educacionais" 4ª edição/2026 (anexo rede146) e "Documento Orientador" 2026 [Certo]:
//! Start by Alura = Tecnologia e Inovação (EF) e Programação (itinerário de Matemática e Ciências da Natureza, 2ª e 3ª
//! séries); Khan Academy = Matemática do EM; Matific = Matemática do EF; Leia SP e Redação Paulista = Redação e
//! Leitura e Língua Portuguesa; Speak = Língua Inglesa; Robótica (MakeCode) = Tecnologia e Robótica; Prova Paulista =
//! todas as turmas (o técnico tem prova própria na 2ª série). O professor entra pelo Centro de Mídias (CMSP); o aluno,
//! pela Sala do Futuro.
//!
//! A conta é feita no aparelho com os NOMES das disciplinas das aulas do professor (nunca dado de aluno).

/// Uma plataforma: nome, portal do Ordoc que abre (id do `ordoc_portais::Portal`) e para quem serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plataforma {
    pub nome: &'static str,
    pub portal: &'static str,
    pub para: &'static str,
    regra: Regra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Regra {
    /// Serve a todo professor com aula.
    Todos,
    /// Serve a quem tem uma disciplina que CONTÉM um destes trechos (nome sem acento, maiúsculo).
    Contem(&'static [&'static str]),
    /// Alura: o componente "Programação" do itinerário (nome exato) ou "Tecnologia e Inovação". "Programação
    /// Back-End" do técnico NÃO é esse componente.
    Alura,
}

const fn p(nome: &'static str, portal: &'static str, para: &'static str, regra: Regra) -> Plataforma {
    Plataforma { nome, portal, para, regra }
}

pub const TODAS: [Plataforma; 9] = [
    p("Prova Paulista", "CentroDeMidias", "todas as turmas; o técnico tem prova própria na 2ª série", Regra::Todos),
    p("Tarefa SP", "SalaDoFuturo", "tarefas de todas as turmas", Regra::Todos),
    p("Redação Paulista", "CentroDeMidias", "Redação e Leitura e Língua Portuguesa", Regra::Contem(&["REDACAO", "LINGUA PORTUGUESA"])),
    p("Leia SP", "CentroDeMidias", "Redação e Leitura e Língua Portuguesa", Regra::Contem(&["LEITURA", "LINGUA PORTUGUESA"])),
    p("Khan Academy", "KhanAcademy", "Matemática do Ensino Médio", Regra::Contem(&["MATEMATICA"])),
    p("Matific", "Matific", "Matemática do Ensino Fundamental", Regra::Contem(&["MATEMATICA"])),
    p("Start by Alura", "Alura", "Tecnologia e Inovação (EF) e Programação (itinerário, 2ª e 3ª séries)", Regra::Alura),
    p("Speak", "SalaDoFuturo", "Língua Inglesa", Regra::Contem(&["INGLES", "LINGUA INGLESA"])),
    p("Robótica (MakeCode)", "SalaDoFuturo", "Tecnologia e Robótica", Regra::Contem(&["ROBOTICA"])),
];

/// Nome da disciplina sem acento e em maiúsculas (como a SED escreve, às vezes com acento).
pub fn normalizar(d: &str) -> String {
    d.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => 'A',
            'é' | 'ê' | 'É' | 'Ê' => 'E',
            'í' | 'Í' => 'I',
            'ó' | 'ô' | 'õ' | 'Ó' | 'Ô' | 'Õ' => 'O',
            'ú' | 'Ú' => 'U',
            'ç' | 'Ç' => 'C',
            outro => outro.to_ascii_uppercase(),
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Plataforma {
    /// A disciplina (já normalizada) que faz esta plataforma servir ao professor, se houver.
    pub fn motivo<'a>(&self, disciplinas: &'a [String]) -> Option<&'a str> {
        disciplinas
            .iter()
            .find(|d| match self.regra {
                Regra::Todos => true,
                Regra::Contem(trechos) => trechos.iter().any(|t| d.contains(t)),
                Regra::Alura => d.as_str() == "PROGRAMACAO" || d.starts_with("TECNOLOGIA E INOVACAO"),
            })
            .map(String::as_str)
    }
}

/// Separa as plataformas em (para as aulas do professor, outras de acesso livre). Sem disciplina conhecida, todas
/// ficam em "outras" (o Ordoc ainda não leu as aulas).
pub fn separar(disciplinas: &[String]) -> (Vec<(Plataforma, String)>, Vec<Plataforma>) {
    let ds: Vec<String> = disciplinas.iter().map(|d| normalizar(d)).filter(|d| !d.is_empty()).collect();
    let mut suas = Vec::new();
    let mut outras = Vec::new();
    for pl in TODAS {
        match (ds.is_empty(), pl.motivo(&ds)) {
            (false, Some(m)) => suas.push((pl, m.to_owned())),
            _ => outras.push(pl),
        }
    }
    (suas, outras)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes(v: &[(Plataforma, String)]) -> Vec<&'static str> {
        v.iter().map(|(p, _)| p.nome).collect()
    }

    #[test]
    fn tecnico_de_desenvolvimento_de_sistemas_nao_precisa_da_alura() {
        // as disciplinas do Rafael (27/11/2026), como a SED escreve
        let ds = ["PROGRAMAÇÃO BACK-END".to_owned(), "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO".to_owned(), "CARREIRA E COMPETÊNCIAS".to_owned()];
        let (suas, outras) = separar(&ds);
        assert_eq!(nomes(&suas), vec!["Prova Paulista", "Tarefa SP"]);
        assert!(outras.iter().any(|p| p.nome == "Start by Alura"), "Programação Back-End não é o componente Programação");
        assert!(outras.iter().any(|p| p.nome == "Khan Academy"));
    }

    #[test]
    fn cada_disciplina_puxa_a_sua_plataforma() {
        let (suas, _) = separar(&["Programação".to_owned()]);
        assert!(nomes(&suas).contains(&"Start by Alura"));
        let (suas, _) = separar(&["Tecnologia e Inovação".to_owned()]);
        assert!(nomes(&suas).contains(&"Start by Alura"));
        let (suas, _) = separar(&["MATEMÁTICA".to_owned()]);
        assert!(nomes(&suas).contains(&"Khan Academy") && nomes(&suas).contains(&"Matific"));
        let (suas, _) = separar(&["REDAÇÃO E LEITURA".to_owned()]);
        assert!(nomes(&suas).contains(&"Redação Paulista") && nomes(&suas).contains(&"Leia SP"));
        let (suas, _) = separar(&["LÍNGUA INGLESA".to_owned()]);
        assert!(nomes(&suas).contains(&"Speak"));
        let (suas, outras) = separar(&[]);
        assert!(suas.is_empty() && outras.len() == TODAS.len(), "sem aulas lidas: tudo em outras");
    }
}
