//! Documentação do professor na pasta da escola (OneDrive/Teams da SEDUC): para cada turma, componente e semana
//! do bimestre, se há PLANO de aula, REGISTRO da aula e registro ADAPTADO; e quantos PEI (Plano Educacional
//! Individualizado) há por turma. É o que a escola confere na pasta para a Avaliação de Desempenho ("360").
//!
//! Só olha CAMINHOS de arquivo (quem chama lê a pasta pelo `NuvemPasta` ou pelo disco); nunca abre arquivo. De PEI
//! só conta: o nome do arquivo pode ter nome de estudante e não sai daqui. A norma (Portaria Conjunta SUCOR-SUPED
//! nº 01/2026, Comunicado COMOB nº 37/2026) não lista documentos: a lista é a da escola, configurável em
//! [`ConfigDocumentacao`].

use serde::{Deserialize, Serialize};

use crate::relatorio_aluno::normalizar;

/// Tipo de documento reconhecido pelo nome do arquivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoDocumento {
    Plano,
    Registro,
    Adaptado,
    Roteiro,
    Guia,
    Pei,
}

impl TipoDocumento {
    pub fn nome(self) -> &'static str {
        match self {
            TipoDocumento::Plano => "plano",
            TipoDocumento::Registro => "registro",
            TipoDocumento::Adaptado => "registro adaptado",
            TipoDocumento::Roteiro => "roteiro",
            TipoDocumento::Guia => "guia",
            TipoDocumento::Pei => "PEI",
        }
    }
}

/// Turma e os componentes que o professor dá nela.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurmaComponentes {
    /// Série + letra, ex.: "2A".
    pub turma: String,
    /// Nomes canônicos (os de [`COMPONENTES`]): "Redes", "Ágeis", "Lógica", "Back-End", "Front-End", "Banco de Dados".
    pub componentes: Vec<String>,
}

/// O que conferir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDocumentacao {
    pub turmas: Vec<TurmaComponentes>,
    /// Semanas do bimestre a conferir (ex.: 21 a 26).
    pub semanas: Vec<u32>,
    /// O que cada semana de cada componente precisa ter.
    pub esperado: Vec<TipoDocumento>,
}

/// Uma semana com falta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaltaSemana {
    pub semana: u32,
    pub falta: Vec<TipoDocumento>,
}

/// Situação de um componente numa turma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinhaDocumentacao {
    pub turma: String,
    pub componente: String,
    pub semanas: u32,
    pub completas: u32,
    pub faltas: Vec<FaltaSemana>,
}

/// Resultado da conferência (só contagens e semanas; nenhum nome de arquivo).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ConferenciaDocumentacao {
    pub documentos_lidos: u32,
    pub percentual: f64,
    pub linhas: Vec<LinhaDocumentacao>,
    /// (turma ou "?", quantidade de PEI).
    pub pei_por_turma: Vec<(String, u32)>,
}

/// Componentes conhecidos: (nome canônico, trechos do nome normalizado que o identificam).
pub const COMPONENTES: &[(&str, &[&str])] = &[
    ("Redes", &["redes"]),
    ("Ágeis", &["ageis", "agil", "metodologias", "processos de desenvolvimento"]),
    ("Lógica", &["logica"]),
    ("Back-End", &["back end", "backend"]),
    ("Front-End", &["front end", "frontend"]),
    ("Banco de Dados", &["banco de dados", "modelagem", " bd "]),
];

fn tem_palavra(texto: &str, palavra: &str) -> bool {
    texto.split(' ').any(|p| p == palavra)
}

/// Tipo do documento pelo nome do arquivo (`None`: não é documento da lista).
pub fn tipo_do_arquivo(nome: &str) -> Option<TipoDocumento> {
    let n = normalizar(nome);
    if tem_palavra(&n, "pei") || tem_palavra(&n, "paee") || n.contains("plano educacional individualizado") {
        return Some(TipoDocumento::Pei);
    }
    if n.contains("adaptad") {
        return Some(TipoDocumento::Adaptado);
    }
    if ["plano de aula", "plano semanal", "plano quinzenal", "planosemanal", "plano aula"].iter().any(|t| n.contains(t)) {
        return Some(TipoDocumento::Plano);
    }
    if n.contains("roteiro do professor") {
        return Some(TipoDocumento::Roteiro);
    }
    if n.contains("guia do professor") {
        return Some(TipoDocumento::Guia);
    }
    if n.contains("registro da aula") || n.contains("registro de aula") {
        return Some(TipoDocumento::Registro);
    }
    None
}

/// Componente pela pasta mais funda que o nomeia (a pasta do professor, "Fulano (Redes - Des. SW)", não decide).
pub fn componente_do_caminho(caminho: &str) -> Option<&'static str> {
    for parte in caminho.split(['/', '\\']).rev() {
        let n = format!(" {} ", normalizar(parte));
        for (nome, trechos) in COMPONENTES {
            if trechos.iter().any(|t| n.contains(t)) {
                return Some(nome);
            }
        }
    }
    None
}

/// `s21a3` dentro de qualquer palavra (inclusive no código do material, `sisano1c1b4s21a4aluno`).
fn codigo_de_aula(palavra: &str) -> Option<u32> {
    let b = palavra.as_bytes();
    (0..b.len().saturating_sub(4)).find_map(|i| {
        (b[i] == b's' && b[i + 1].is_ascii_digit() && b[i + 2].is_ascii_digit() && b[i + 3] == b'a'
            && b.get(i + 4).is_some_and(u8::is_ascii_digit))
        .then(|| u32::from(b[i + 1] - b'0') * 10 + u32::from(b[i + 2] - b'0'))
    })
}

/// Semana do bimestre: o código da aula (S21A3) ou "semana 21".
pub fn semana_do_caminho(caminho: &str) -> Option<u32> {
    let n = normalizar(caminho);
    let palavras: Vec<&str> = n.split(' ').collect();
    // "Plano de Aula Semanal S22": a palavra s22 sozinha
    let so_semana = |p: &str| (p.len() == 3 && p.starts_with('s')).then(|| p[1..].parse().ok()).flatten();
    palavras.iter().find_map(|p| codigo_de_aula(p)).or_else(|| palavras.iter().find_map(|p| so_semana(p))).or_else(|| {
        palavras.windows(2).find_map(|w| (w[0] == "semana").then(|| w[1].parse().ok()).flatten())
    })
}

/// Turmas citadas no caminho ("2º A", "2ª Série C", "3B"); o código da aula (S22A3) não conta como turma.
pub fn turmas_do_caminho(caminho: &str) -> Vec<String> {
    let n = normalizar(caminho);
    let p: Vec<&str> = n.split(' ').filter(|w| codigo_de_aula(w).is_none() && !w.contains("ano1") && !w.contains("ano2")).collect();
    let letra = |w: &str| matches!(w, "a" | "b" | "c");
    let mut achadas = Vec::new();
    for (i, w) in p.iter().enumerate() {
        let t = if w.len() == 2 && matches!(&w[..1], "2" | "3") && letra(&w[1..]) {
            Some(w.to_ascii_uppercase())
        } else if matches!(*w, "2" | "3") {
            match (p.get(i + 1), p.get(i + 2)) {
                (Some(l), _) if letra(l) => Some(format!("{w}{}", l.to_ascii_uppercase())),
                (Some(&"serie"), Some(l)) if letra(l) => Some(format!("{w}{}", l.to_ascii_uppercase())),
                _ => None,
            }
        } else {
            None
        };
        if let Some(t) = t {
            if !achadas.contains(&t) {
                achadas.push(t);
            }
        }
    }
    achadas
}

/// Configuração tirada da própria pasta, quando o professor não disse as turmas nem as semanas: os componentes e
/// turmas que aparecem nos caminhos (componente sem turma vira a turma "—") e as semanas da menor à maior achada.
pub fn config_inferida<'a>(caminhos: impl IntoIterator<Item = &'a str> + Clone, base: &ConfigDocumentacao) -> ConfigDocumentacao {
    let mut cfg = base.clone();
    if cfg.esperado.is_empty() {
        cfg.esperado = vec![TipoDocumento::Plano, TipoDocumento::Registro, TipoDocumento::Adaptado];
    }
    if cfg.turmas.is_empty() {
        for cam in caminhos.clone() {
            let Some(c) = componente_do_caminho(cam) else { continue };
            let mut ts = turmas_do_caminho(cam);
            if ts.is_empty() {
                ts.push("—".into());
            }
            for t in ts {
                match cfg.turmas.iter_mut().find(|x| x.turma == t) {
                    Some(x) if !x.componentes.iter().any(|y| y == c) => x.componentes.push(c.into()),
                    Some(_) => {}
                    None => cfg.turmas.push(TurmaComponentes { turma: t, componentes: vec![c.into()] }),
                }
            }
        }
    }
    if cfg.semanas.is_empty() {
        let s: Vec<u32> = caminhos.into_iter().filter_map(semana_do_caminho).collect();
        if let (Some(&a), Some(&b)) = (s.iter().min(), s.iter().max()) {
            cfg.semanas = (a..=b).collect();
        }
    }
    cfg
}

/// Tela "Documentação da escola": onde ler e o último resultado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct VisaoDocumentacao {
    pub fonte: String,
    /// Começo do nome da pasta em "Compartilhados comigo" (ex.: "PEI - ESCOLA").
    pub pasta: String,
    /// Subpasta do professor dentro dela (ex.: "TÉCNICO/Fulano").
    pub dentro: String,
    pub atualizado: String,
    pub conferencia: Option<ConferenciaDocumentacao>,
}

/// Confere a lista de caminhos (relativos à pasta da escola) contra a configuração.
pub fn conferir<'a>(caminhos: impl IntoIterator<Item = &'a str>, cfg: &ConfigDocumentacao) -> ConferenciaDocumentacao {
    use std::collections::{BTreeMap, HashSet};
    let mut achado: HashSet<(String, String, u32, TipoDocumento)> = HashSet::new();
    let mut pei: BTreeMap<String, u32> = BTreeMap::new();
    let mut lidos = 0u32;
    let tem_componente = |t: &str, c: &str| cfg.turmas.iter().any(|x| x.turma == t && x.componentes.iter().any(|y| y == c));
    for cam in caminhos {
        let nome = cam.rsplit(['/', '\\']).next().unwrap_or(cam);
        if nome.starts_with("~$") {
            continue;
        }
        let Some(tipo) = tipo_do_arquivo(nome) else { continue };
        let comp = componente_do_caminho(cam);
        let mut turmas: Vec<String> = turmas_do_caminho(cam);
        if let Some(c) = comp {
            turmas.retain(|t| tem_componente(t, c));
            if turmas.is_empty() {
                // pasta só com o componente: a aula vale para todas as turmas que têm o componente
                turmas = cfg.turmas.iter().filter(|x| x.componentes.iter().any(|y| y == c)).map(|x| x.turma.clone()).collect();
            }
        }
        if tipo == TipoDocumento::Pei {
            if normalizar(nome).contains("modelo") {
                continue; // o modelo em branco não é PEI de estudante
            }
            lidos += 1;
            if turmas.is_empty() {
                *pei.entry("?".into()).or_default() += 1;
            }
            for t in turmas {
                *pei.entry(t).or_default() += 1;
            }
            continue;
        }
        lidos += 1;
        let (Some(c), Some(s)) = (comp, semana_do_caminho(cam)) else { continue };
        for t in turmas {
            achado.insert((t, c.to_owned(), s, tipo));
        }
    }
    let (mut feitos, mut esperados) = (0u32, 0u32);
    let mut linhas = Vec::new();
    for tc in &cfg.turmas {
        for comp in &tc.componentes {
            let mut faltas = Vec::new();
            for &s in &cfg.semanas {
                let falta: Vec<TipoDocumento> = cfg
                    .esperado
                    .iter()
                    .copied()
                    .filter(|&e| !achado.contains(&(tc.turma.clone(), comp.clone(), s, e)))
                    .collect();
                esperados += cfg.esperado.len() as u32;
                feitos += (cfg.esperado.len() - falta.len()) as u32;
                if !falta.is_empty() {
                    faltas.push(FaltaSemana { semana: s, falta });
                }
            }
            linhas.push(LinhaDocumentacao {
                turma: tc.turma.clone(),
                componente: comp.clone(),
                semanas: cfg.semanas.len() as u32,
                completas: (cfg.semanas.len() - faltas.len()) as u32,
                faltas,
            });
        }
    }
    let percentual = if esperados == 0 { 0.0 } else { (1000.0 * f64::from(feitos) / f64::from(esperados)).round() / 10.0 };
    ConferenciaDocumentacao { documentos_lidos: lidos, percentual, linhas, pei_por_turma: pei.into_iter().collect() }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cfg() -> ConfigDocumentacao {
        ConfigDocumentacao {
            turmas: vec![
                TurmaComponentes { turma: "2A".into(), componentes: vec!["Redes".into(), "Ágeis".into()] },
                TurmaComponentes { turma: "2C".into(), componentes: vec!["Redes".into()] },
            ],
            semanas: vec![21, 22],
            esperado: vec![TipoDocumento::Plano, TipoDocumento::Registro, TipoDocumento::Adaptado],
        }
    }

    #[test]
    fn reconhece_tipos_pelo_nome() {
        assert_eq!(tipo_do_arquivo("Plano_de_Aula_Redes_22-10-2026.docx"), Some(TipoDocumento::Plano));
        assert_eq!(tipo_do_arquivo("Plano de Aula Semanal S22.docx"), Some(TipoDocumento::Plano));
        assert_eq!(tipo_do_arquivo("Registro da Aula S21A3 ADAPTADO.docx"), Some(TipoDocumento::Adaptado));
        assert_eq!(tipo_do_arquivo("Registro de aula (S22A3) Processos.odt"), Some(TipoDocumento::Registro));
        assert_eq!(tipo_do_arquivo("PEI estudante X.docx"), Some(TipoDocumento::Pei));
        assert_eq!(tipo_do_arquivo("ROTEIRO_DO_PROFESSOR_22-10-2026.odt"), Some(TipoDocumento::Roteiro));
        assert_eq!(tipo_do_arquivo("tls_arena.py"), None);
    }

    #[test]
    fn codigo_da_aula_nao_e_turma_e_pasta_do_professor_nao_e_componente() {
        let c = "TÉCNICO/Fulano (Redes - Des. SW)/Planos De Aula/Processos De Desenvolvimento De Software/Registro da Aula (S22A3a)/x.docx";
        assert_eq!(componente_do_caminho(c), Some("Ágeis"));
        assert!(turmas_do_caminho(c).is_empty());
        assert_eq!(semana_do_caminho(c), Some(22));
        assert_eq!(semana_do_caminho("a/SISANO1C1B4S21A4ALUNO.pdf"), Some(21));
        assert_eq!(turmas_do_caminho("2º Ano/2º C/Redes/x"), vec!["2C".to_string()]);
        assert_eq!(turmas_do_caminho("2ª Série A e 3B"), vec!["2A".to_string(), "3B".to_string()]);
    }

    #[test]
    fn confere_semanas_e_conta_pei_sem_nome() {
        let caminhos = [
            "Planos De Aula/Redes e Segurança/Registro da Aula (S21A3) SDN/Plano de Aula S21A3.docx",
            "Planos De Aula/Redes e Segurança/Registro da Aula (S21A3) SDN/Registro da Aula S21A3.docx",
            "Planos De Aula/Redes e Segurança/Registro da Aula (S21A3) SDN/Registro da Aula S21A3 ADAPTADO.docx",
            "Planos De Aula/Redes e Segurança (2ª C)/Planos semanais/Plano de Aula Semanal S22.docx",
            "PEI/Redes/PEI 2A estudante ficticio.docx",
            "PEI/Modelo PEI.docx",
        ];
        let r = conferir(caminhos, &cfg());
        assert_eq!(r.documentos_lidos, 5);
        let linha = |t: &str, c: &str| r.linhas.iter().find(|l| l.turma == t && l.componente == c).cloned().unwrap();
        assert_eq!(linha("2A", "Redes").completas, 1); // S21 completa nas duas turmas de Redes
        assert_eq!(linha("2C", "Redes").faltas, vec![FaltaSemana {
            semana: 22,
            falta: vec![TipoDocumento::Registro, TipoDocumento::Adaptado]
        }]);
        assert_eq!(linha("2A", "Ágeis").completas, 0);
        assert_eq!(r.pei_por_turma, vec![("2A".to_string(), 1)]);
        // 2A Redes 3+0, 2A Ágeis 0, 2C Redes 3+1 = 7 de 18
        assert!((r.percentual - 38.9).abs() < 0.01, "{}", r.percentual);
    }

    #[test]
    fn config_inferida_dos_caminhos() {
        let caminhos = ["P/Redes/Registro da Aula (S21A3)/a.docx", "P/Lógica (2ª C)/Plano de Aula Semanal S24.docx"];
        let base = ConfigDocumentacao { turmas: vec![], semanas: vec![], esperado: vec![] };
        let c = config_inferida(caminhos, &base);
        assert_eq!(c.semanas, vec![21, 22, 23, 24]);
        assert!(c.turmas.iter().any(|t| t.turma == "—" && t.componentes == vec!["Redes".to_string()]));
        assert!(c.turmas.iter().any(|t| t.turma == "2C" && t.componentes == vec!["Lógica".to_string()]));
        assert_eq!(c.esperado.len(), 3);
    }
}
