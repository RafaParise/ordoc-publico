//! Registro de aula gerado pelo Ordoc, no modelo que o professor usa no Diário de Classe: a aula oficial da semana
//! (título e objetivo do escopo-sequência, copiados sem mudar), o que foi trabalhado, a atividade de fixação, a
//! Tarefa SP (se foi lançada pelo material digital do próprio registro) e, SE o professor quiser, as ocorrências do
//! dia com o horário.
//!
//! Ocorrência pode citar estudante: o texto é montado e guardado só no aparelho; nada daqui vai para log,
//! telemetria, IA online ou para a ponte com o Univo. O "sim" do professor vem antes de lançar no portal.

use serde::{Deserialize, Serialize};

/// Uma ocorrência da aula (comportamento, saída antecipada, conflito, falta de material, problema de rede...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ocorrencia {
    /// HH:MM em que aconteceu.
    pub hora: String,
    /// Tipo curto: "comportamento", "saída antecipada", "infraestrutura", "outro".
    pub tipo: String,
    /// Descrição como o professor escreveu (pode citar estudante: fica só no aparelho).
    pub descricao: String,
}

/// Tarefa SP lançada junto com o registro (o material digital marcado no registro envia a tarefa).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TarefaDoRegistro {
    /// Código do material digital (ex.: "SISANO1C2B4S24A1A2A3").
    pub material: String,
    /// O professor confirmou que quer enviar a tarefa por este registro.
    pub enviar: bool,
}

/// O que o professor confirma para gerar o registro de UMA aula.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RascunhoRegistro {
    /// Nº da aula na semana do material e a semana (ex.: 1 e 24).
    pub aula: u32,
    pub semana: u32,
    /// Do escopo-sequência, sem alteração.
    pub tema: String,
    pub titulo: String,
    pub objetivo: String,
    /// 21/11/2026 (registro "no padrão SEDUC", pronto para o apoio presencial do PEC): colunas oficiais do
    /// escopo-sequência, sem mudar. Vazias = a linha não aparece.
    #[serde(default)]
    pub unidade: String,
    /// "teórica" ou "prática".
    #[serde(default)]
    pub carga: String,
    #[serde(default)]
    pub habilidade_tecnica: String,
    #[serde(default)]
    pub habilidade_socioemocional: String,
    #[serde(default)]
    pub objeto_conhecimento: String,
    #[serde(default)]
    pub bncc: String,
    /// O que foi trabalhado (o professor pode editar).
    pub desenvolvimento: String,
    /// Atividade de fixação para os alunos (opcional).
    pub fixacao: String,
    pub tarefa: Option<TarefaDoRegistro>,
    /// Ocorrências do dia; só entram no texto se `incluir_ocorrencias` for verdadeiro.
    pub ocorrencias: Vec<Ocorrencia>,
    pub incluir_ocorrencias: bool,
}

/// Erros de um rascunho incompleto (a tela pede o que falta antes do "sim").
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErroRegistro {
    #[error("falta o título ou o objetivo oficial da aula")]
    SemConteudoOficial,
    #[error("ocorrência sem horário (HH:MM)")]
    OcorrenciaSemHora,
    #[error("o texto passou do limite do Diário ({0} caracteres)")]
    Longo(usize),
}

/// Limite prático do campo do Diário [Provável: registros de ~1.300 caracteres já salvaram].
pub const LIMITE_TEXTO: usize = 3000;

fn hora_valida(h: &str) -> bool {
    let b = h.as_bytes();
    b.len() == 5 && b[2] == b':' && b[..2].iter().chain(&b[3..]).all(u8::is_ascii_digit) && h[..2] < *"24" && h[3..] < *"60"
}

/// O texto do registro, no modelo do professor.
pub fn montar_texto(r: &RascunhoRegistro) -> Result<String, ErroRegistro> {
    if r.titulo.trim().is_empty() || r.objetivo.trim().is_empty() {
        return Err(ErroRegistro::SemConteudoOficial);
    }
    let titulo = r.titulo.split_once(':').map(|(_, t)| t.trim()).unwrap_or(r.titulo.trim());
    let mut t = format!("Aula {} (Semana {}) – {}. {}", r.aula, r.semana, r.tema.trim(), titulo);
    // mesmas palavras das colunas da planilha oficial (a mesma língua do plano, da Tarefa SP e do PEC)
    let mut ficha = Vec::new();
    match (r.unidade.trim(), r.carga.trim()) {
        ("", "") => {}
        (u, "") => ficha.push(format!("Unidade curricular: {u}.")),
        ("", c) => ficha.push(format!("Aula {c}.")),
        (u, c) => ficha.push(format!("Unidade curricular: {u} (aula {c}).")),
    }
    ficha.push(format!("Objetivo da aula: {}", r.objetivo.trim()));
    for (rotulo, valor) in [
        ("Habilidade técnica", &r.habilidade_tecnica),
        ("Habilidade socioemocional", &r.habilidade_socioemocional),
        ("Objeto de conhecimento", &r.objeto_conhecimento),
        ("BNCC", &r.bncc),
    ] {
        if !valor.trim().is_empty() {
            ficha.push(format!("{rotulo}: {}", valor.trim()));
        }
    }
    t.push_str(&format!("\n\n{}", ficha.join("\n")));
    if !r.desenvolvimento.trim().is_empty() {
        t.push_str(&format!("\n\n{}", r.desenvolvimento.trim()));
    }
    if !r.fixacao.trim().is_empty() {
        t.push_str(&format!("\n\nTarefa / Atividade de Fixação (para os alunos): {}", r.fixacao.trim()));
    }
    if let Some(tf) = r.tarefa.as_ref().filter(|x| x.enviar && !x.material.trim().is_empty()) {
        t.push_str(&format!(
            "\n\nTarefa SP: material digital {} marcado neste registro (envio da tarefa pelo registro de aula).",
            tf.material.trim()
        ));
    }
    if r.incluir_ocorrencias && !r.ocorrencias.is_empty() {
        let mut oc = r.ocorrencias.clone();
        if oc.iter().any(|o| !hora_valida(&o.hora)) {
            return Err(ErroRegistro::OcorrenciaSemHora);
        }
        oc.sort_by(|a, b| a.hora.cmp(&b.hora));
        t.push_str("\n\nOcorrências da aula:");
        for o in oc {
            t.push_str(&format!("\n- {} ({}): {}", o.hora, o.tipo.trim(), o.descricao.trim()));
        }
    }
    let n = t.chars().count();
    if n > LIMITE_TEXTO {
        return Err(ErroRegistro::Longo(n));
    }
    Ok(t)
}

/// A pergunta que a tela faz antes de gerar o registro, quando há ocorrência anotada no dia.
pub fn pergunta_ocorrencias(ocorrencias: &[Ocorrencia]) -> Option<String> {
    (!ocorrencias.is_empty()).then(|| {
        format!(
            "Há {} ocorrência(s) anotada(s) nesta aula. Quer incluir no registro (com o horário)?",
            ocorrencias.len()
        )
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn base() -> RascunhoRegistro {
        RascunhoRegistro {
            aula: 1,
            semana: 24,
            tema: "Tema fictício".into(),
            titulo: "Aula 1: Título fictício".into(),
            objetivo: "Objetivo fictício.".into(),
            desenvolvimento: "Exposição dialogada.".into(),
            fixacao: "Exercício fictício.".into(),
            ..Default::default()
        }
    }

    #[test]
    fn ficha_oficial_com_as_palavras_da_planilha() {
        let mut r = base();
        r.unidade = "U5 – Unidade fictícia".into();
        r.carga = "prática".into();
        r.habilidade_tecnica = "Habilidade técnica fictícia.".into();
        r.habilidade_socioemocional = "Habilidade socioemocional fictícia.".into();
        r.objeto_conhecimento = "1. Objeto fictício".into();
        r.bncc = "Competência Geral 5 – Cultura digital".into();
        let t = montar_texto(&r).unwrap();
        assert!(t.contains("Unidade curricular: U5 – Unidade fictícia (aula prática)."), "{t}");
        assert!(t.contains("Objetivo da aula: Objetivo fictício."));
        assert!(t.contains("Habilidade técnica: Habilidade técnica fictícia."));
        assert!(t.contains("BNCC: Competência Geral 5 – Cultura digital"));
        // sem os campos novos, nenhuma linha vazia
        assert!(!montar_texto(&base()).unwrap().contains("Habilidade"));
    }

    #[test]
    fn modelo_do_professor_com_tarefa() {
        let mut r = base();
        r.tarefa = Some(TarefaDoRegistro { material: "SISANO1C2B4S24A1A2A3".into(), enviar: true });
        let t = montar_texto(&r).unwrap();
        assert!(t.starts_with("Aula 1 (Semana 24) – Tema fictício. Título fictício"));
        assert!(t.contains("Objetivo da aula: Objetivo fictício."));
        assert!(t.contains("Tarefa / Atividade de Fixação"));
        assert!(t.contains("Tarefa SP: material digital SISANO1C2B4S24A1A2A3"));
        assert!(!t.contains("Ocorrências"));
    }

    #[test]
    fn ocorrencias_so_quando_o_professor_quer_e_em_ordem_de_hora() {
        let mut r = base();
        r.ocorrencias = vec![
            Ocorrencia { hora: "09:10".into(), tipo: "infraestrutura".into(), descricao: "internet caiu".into() },
            Ocorrencia { hora: "08:50".into(), tipo: "comportamento".into(), descricao: "conversa fictícia".into() },
        ];
        assert!(!montar_texto(&r).unwrap().contains("Ocorrências"));
        assert!(pergunta_ocorrencias(&r.ocorrencias).unwrap().contains("2 ocorrência"));
        r.incluir_ocorrencias = true;
        let t = montar_texto(&r).unwrap();
        let a = t.find("08:50").unwrap();
        let b = t.find("09:10").unwrap();
        assert!(a < b);
        r.ocorrencias[0].hora = "9h".into();
        assert_eq!(montar_texto(&r), Err(ErroRegistro::OcorrenciaSemHora));
    }

    #[test]
    fn sem_conteudo_oficial_nao_gera() {
        let mut r = base();
        r.objetivo.clear();
        assert_eq!(montar_texto(&r), Err(ErroRegistro::SemConteudoOficial));
        assert!(pergunta_ocorrencias(&[]).is_none());
    }
}
