//! PEI (Plano Educacional Individualizado) -> qual versão do REGISTRO ADAPTADO entregar a cada estudante.
//!
//! As aulas práticas têm três versões adaptadas com o mesmo conteúdo e o mesmo gabarito (Aulas Práticas, 19/11/2026):
//! - **A**: rotina previsível e linguagem literal (indicada para TEA);
//! - **B**: apoio concreto, exemplo resolvido e atividades mínimas com estrela (deficiência intelectual);
//! - **C**: leitura apoiada, lista de conferência, calculadora e tempo extra (dificuldade de aprendizagem: dislexia,
//!   discalculia, disgrafia, TDAH).
//!
//! O texto do PEI é dado de SAÚDE do estudante (LGPD, dado sensível): este módulo roda só no aparelho, com regras
//! fixas de palavras (nada de IA online), e o que ele devolve é o perfil, nunca trechos do laudo. A versão é uma
//! SUGESTÃO para o professor, que confere no PEI.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Perfil {
    /// Transtorno do espectro autista.
    Tea,
    /// Deficiência intelectual.
    Di,
    /// Dificuldade/transtorno de aprendizagem (dislexia, discalculia, disgrafia, TDAH).
    Aprendizagem,
}

impl Perfil {
    pub fn rotulo(self) -> &'static str {
        match self {
            Perfil::Tea => "TEA",
            Perfil::Di => "deficiência intelectual",
            Perfil::Aprendizagem => "dificuldade de aprendizagem",
        }
    }
}

/// Versão do registro adaptado: "A", "B" ou "C".
pub fn versao_do_perfil(p: Perfil) -> &'static str {
    match p {
        Perfil::Tea => "A",
        Perfil::Di => "B",
        Perfil::Aprendizagem => "C",
    }
}

/// Termos de cada perfil (texto já normalizado: minúsculas, sem acento, espaço simples). CID-10 e CID-11 entram
/// pelo código (F84, F70-F79, F81, F90; 6A02, 6A00, 6A03, 6A05).
const TERMOS: &[(Perfil, &[&str])] = &[
    (
        Perfil::Tea,
        &[
            "autismo", "autista", "transtorno do espectro autista", "espectro autista", "espectro do autismo",
            "sindrome de asperger", "asperger", " tea ", "f84", "6a02",
        ],
    ),
    (
        Perfil::Di,
        &[
            "deficiencia intelectual", "deficiencia mental", "atraso cognitivo", "atraso global do desenvolvimento",
            "deficit cognitivo", "deficit intelectual", "f70", "f71", "f72", "f73", "f78", "f79", "6a00",
        ],
    ),
    (
        Perfil::Aprendizagem,
        &[
            "dificuldade de aprendizagem", "dificuldades de aprendizagem", "transtorno especifico da aprendizagem",
            "transtorno de aprendizagem", "transtornos de aprendizagem", "dislexia", "disgrafia", "discalculia",
            "disortografia", "tdah", "deficit de atencao", "hiperatividade", "f81", "f90", "6a03", "6a05",
        ],
    ),
];

/// Palavras que, logo antes do termo, negam o diagnóstico ("não apresenta TEA", "descartado TDAH").
const NEGACOES: &[&str] = &["nao ", "sem ", "descart", "nega ", "exclui", "investigacao", "suspeita", "hipotese"];

/// Minúsculas, sem acento, pontuação vira espaço e espaços repetidos viram um só (com espaço nas pontas, para
/// achar "tea" como palavra).
pub fn normalizar(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len() + 2);
    s.push(' ');
    let mut espaco = true;
    for c in texto.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if c == ' ' {
            if !espaco {
                s.push(' ');
            }
            espaco = true;
        } else {
            s.push(c);
            espaco = false;
        }
    }
    if !espaco {
        s.push(' ');
    }
    s
}

/// Palavras que, logo DEPOIS do termo, tiram a certeza ("TEA em investigação", "TDAH descartado").
const NEGACOES_DEPOIS: &[&str] = &[" em investigacao", " a esclarecer", " a confirmar", " descart", " suspeit", " em avaliacao"];

/// O termo aparece sem negação logo antes (até 30 letras) nem dúvida logo depois (até 25 letras).
fn aparece_afirmado(texto: &str, termo: &str) -> bool {
    let mut inicio = 0;
    while let Some(pos) = texto[inicio..].find(termo) {
        let abs = inicio + pos;
        let antes_ini = texto[..abs].char_indices().rev().nth(29).map_or(0, |(i, _)| i);
        let antes = &texto[antes_ini..abs];
        let fim = abs + termo.len();
        let depois_fim = texto[fim..].char_indices().nth(25).map_or(texto.len(), |(i, _)| fim + i);
        let depois = &texto[fim.saturating_sub(1)..depois_fim];
        if !NEGACOES.iter().any(|n| antes.contains(n)) && !NEGACOES_DEPOIS.iter().any(|n| depois.contains(n)) {
            return true;
        }
        inicio = abs + termo.len().max(1);
    }
    false
}

/// Caixa de marcar no começo de `s` (formulário de PEI): `Some(true)` marcada ("☒", "(x)", "[X]"), `Some(false)`
/// desmarcada ("☐", "( )", "[ ]") e o tamanho em bytes do marcador.
fn caixa_de_marcar(s: &str) -> Option<(bool, usize)> {
    let mut cs = s.char_indices();
    let (_, c) = cs.next()?;
    match c {
        // "○" fica de fora: é marcador de lista comum e apagaria texto de verdade
        '☐' | '□' | '❑' | '❒' => return Some((false, c.len_utf8())),
        '☒' | '☑' | '✓' | '✔' | '✗' | '✘' => return Some((true, c.len_utf8())),
        '(' | '[' => {}
        _ => return None,
    }
    let fecha = if c == '(' { ')' } else { ']' };
    let mut marcada = false;
    for (i, d) in cs.take(8) {
        match d {
            ' ' | '\u{a0}' | '\t' | '_' => {}
            'x' | 'X' | '✓' | '✔' if !marcada => marcada = true,
            d if d == fecha => return Some((marcada, i + d.len_utf8())),
            _ => return None,
        }
    }
    None
}

/// Tira de uma frase as opções NÃO marcadas de um formulário ("☐ TEA ☐ Deficiência intelectual ☒ TDAH" fica
/// só "TDAH"). Duas convenções: rótulo DEPOIS da caixa ("☐ TEA") e rótulo ANTES ("TEA ( ) DI (x)"), reconhecida
/// quando a frase termina numa caixa. O rótulo de uma caixa vazia some.
fn sem_opcoes_desmarcadas(frase: &str) -> String {
    let mut pecas = vec![String::new()];
    let mut marcas: Vec<bool> = Vec::new();
    let mut i = 0;
    while let Some(c) = frase[i..].chars().next() {
        if let Some((marcada, tam)) = caixa_de_marcar(&frase[i..]) {
            marcas.push(marcada);
            pecas.push(String::new());
            i += tam;
            continue;
        }
        if let Some(p) = pecas.last_mut() {
            p.push(c);
        }
        i += c.len_utf8();
    }
    if marcas.is_empty() {
        return frase.to_owned();
    }
    let rotulo_antes = pecas.last().is_some_and(|p| !p.chars().any(char::is_alphanumeric));
    let mantidas: Vec<&str> = if rotulo_antes {
        pecas.iter().zip(&marcas).filter(|(_, m)| **m).map(|(p, _)| p.as_str()).collect()
    } else {
        // a primeira peça é o enunciado ("Público-alvo:"); cada outra é o rótulo da caixa anterior
        std::iter::once(pecas[0].as_str())
            .chain(pecas[1..].iter().zip(&marcas).filter(|(_, m)| **m).map(|(p, _)| p.as_str()))
            .collect()
    };
    mantidas.join(" ")
}

/// Os perfis citados no texto do PEI (sem repetir, em ordem fixa).
pub fn perfis_do_texto(texto: &str) -> Vec<Perfil> {
    // frase por frase: a negação de uma frase ("Não apresenta TEA.") não vale para a seguinte; opção de formulário
    // sem marcar não conta (o modelo de PEI lista todos os perfis com caixas)
    let partes: Vec<&str> = texto.split_inclusive(['.', ';', '\n', '!', '?']).collect();
    let limpas: Vec<String> = partes.iter().map(|f| normalizar(&sem_opcoes_desmarcadas(f))).collect();
    // pergunta do formulário ("Possui laudo de TEA? Sim ( ) Não (x)"): só vale se a resposta seguinte for "sim"
    let frases: Vec<String> = limpas
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            // a resposta é a próxima parte que não é só espaço/quebra de linha
            !partes[*i].ends_with('?')
                || (i + 1..partes.len())
                    .find(|j| !partes[*j].trim().is_empty())
                    .is_some_and(|j| limpas[j].starts_with(" sim "))
        })
        .map(|(_, f)| f.clone())
        .collect();
    let mut achados: Vec<Perfil> = TERMOS
        .iter()
        .filter(|(_, termos)| termos.iter().any(|termo| frases.iter().any(|f| aparece_afirmado(f, termo))))
        .map(|(p, _)| *p)
        .collect();
    achados.sort();
    achados.dedup();
    achados
}

/// A versão indicada quando há mais de um perfil: a de MAIS apoio vence (B > A > C). TEA com deficiência
/// intelectual = B (o apoio concreto vale também para quem é autista); TEA com TDAH = A.
pub fn versao_indicada(perfis: &[Perfil]) -> Option<&'static str> {
    [Perfil::Di, Perfil::Tea, Perfil::Aprendizagem].into_iter().find(|p| perfis.contains(p)).map(versao_do_perfil)
}

/// Um PEI lido (no aparelho). `estudante` é o nome do arquivo sem extensão: fica só na tela do professor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeiLido {
    pub estudante: String,
    /// Turma achada no caminho ("3B") ou "?".
    pub turma: String,
    pub perfis: Vec<Perfil>,
    /// "A", "B", "C" ou vazio (PEI sem nenhum dos três perfis, ou que não deu para ler).
    pub versao: String,
    /// Por que não sugeriu versão ("PDF: conferir à mão", "não citou TEA, DI nem dificuldade de aprendizagem").
    #[serde(default)]
    pub observacao: String,
}

/// Contagem por turma, para a tela e o Univo (sem nome).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ResumoTurmaPei {
    pub turma: String,
    pub total: u32,
    pub a: u32,
    pub b: u32,
    pub c: u32,
    pub sem_versao: u32,
}

pub fn resumo(lidos: &[PeiLido]) -> Vec<ResumoTurmaPei> {
    let mut por: std::collections::BTreeMap<String, ResumoTurmaPei> = std::collections::BTreeMap::new();
    for l in lidos {
        let r = por.entry(l.turma.clone()).or_insert_with(|| ResumoTurmaPei { turma: l.turma.clone(), ..Default::default() });
        r.total += 1;
        match l.versao.as_str() {
            "A" => r.a += 1,
            "B" => r.b += 1,
            "C" => r.c += 1,
            _ => r.sem_versao += 1,
        }
    }
    por.into_values().collect()
}

/// Monta o `PeiLido` a partir do caminho do arquivo e do texto extraído (ou do motivo de não ter texto).
pub fn ler_pei(caminho: &str, texto: Result<&str, &str>) -> PeiLido {
    let nome = caminho.rsplit(['/', '\\']).next().unwrap_or(caminho);
    let estudante = nome.rsplit_once('.').map_or(nome, |(n, _)| n).trim().to_owned();
    let turma = crate::documentacao::turmas_do_caminho(caminho).into_iter().next().unwrap_or_else(|| "?".into());
    match texto {
        Ok(t) => {
            let perfis = perfis_do_texto(t);
            let versao = versao_indicada(&perfis).unwrap_or_default().to_owned();
            let observacao = if versao.is_empty() {
                "o PEI não cita TEA, deficiência intelectual nem dificuldade de aprendizagem: conferir à mão".to_owned()
            } else {
                String::new()
            };
            PeiLido { estudante, turma, perfis, versao, observacao }
        }
        Err(motivo) => PeiLido { estudante, turma, perfis: Vec::new(), versao: String::new(), observacao: motivo.to_owned() },
    }
}

/// O que a tela mostra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct VisaoPei {
    pub atualizado: String,
    pub turmas: Vec<ResumoTurmaPei>,
    /// Nomes só na tela do aparelho.
    pub estudantes: Vec<PeiLido>,
}

#[cfg(test)]
mod testes {
    use super::*;

    // Textos FICTÍCIOS escritos para o teste (nenhum PEI real).
    #[test]
    fn acha_cada_perfil_pelo_termo_e_pelo_cid() {
        assert_eq!(perfis_do_texto("Diagnóstico: Transtorno do Espectro Autista (CID F84.0)."), vec![Perfil::Tea]);
        assert_eq!(perfis_do_texto("Laudo de deficiência intelectual leve."), vec![Perfil::Di]);
        assert_eq!(perfis_do_texto("Apresenta DISLEXIA e dificuldade na leitura."), vec![Perfil::Aprendizagem]);
        assert_eq!(perfis_do_texto("CID 6A05 (TDAH)."), vec![Perfil::Aprendizagem]);
        assert_eq!(perfis_do_texto("Hipótese diagnóstica: TEA."), Vec::<Perfil>::new(), "hipótese não é laudo");
        assert_eq!(perfis_do_texto("Não apresenta TEA. Laudo: discalculia."), vec![Perfil::Aprendizagem]);
        assert!(perfis_do_texto("O estudante gosta de teatro e de chá-mate.").is_empty(), "'tea' dentro de palavra não conta");
        assert!(perfis_do_texto("Diagnóstico: TEA em investigação.").is_empty(), "dúvida depois do termo");
        assert!(perfis_do_texto("TDAH descartado pela equipe.").is_empty());
    }

    #[test]
    fn formulario_com_caixas_so_conta_o_que_esta_marcado() {
        // modelo de PEI fictício: todas as opções aparecem; só a marcada é do estudante
        let glifos = "Público-alvo: ☐ TEA ☐ Deficiência intelectual ☒ Dislexia ☐ TDAH";
        assert_eq!(perfis_do_texto(glifos), vec![Perfil::Aprendizagem]);
        let parenteses = "( ) Transtorno do Espectro Autista (X) Deficiência intelectual ( ) TDAH";
        assert_eq!(perfis_do_texto(parenteses), vec![Perfil::Di]);
        let colchetes = "[ ] autismo [x] TEA [  ] discalculia";
        assert_eq!(perfis_do_texto(colchetes), vec![Perfil::Tea]);
        assert!(perfis_do_texto("☐ TEA ☐ DI ☐ TDAH").is_empty(), "nada marcado = nenhum perfil");
        // rótulo ANTES da caixa (a frase termina numa caixa)
        let antes = "Público-alvo: TEA ( ) Deficiência intelectual (X) Dislexia ( )";
        assert_eq!(perfis_do_texto(antes), vec![Perfil::Di]);
        // linha seguinte não herda a caixa vazia; parênteses de texto comum não são caixa
        assert_eq!(perfis_do_texto("☐ TEA\nLaudo de dislexia (CID F81)."), vec![Perfil::Aprendizagem]);
        // pergunta de sim/não: vale a resposta marcada
        assert!(perfis_do_texto("Possui laudo de TEA? Sim ( ) Não (x)").is_empty());
        assert!(perfis_do_texto("Possui laudo de TEA? ( ) Sim ( ) Não").is_empty(), "sem resposta não conta");
        assert_eq!(perfis_do_texto("Possui laudo de TEA? (x) Sim ( ) Não"), vec![Perfil::Tea]);
        assert_eq!(perfis_do_texto("Possui laudo de TEA?\nSim. Laudo de 2024."), vec![Perfil::Tea]);
    }

    #[test]
    fn mais_de_um_perfil_fica_com_o_de_mais_apoio() {
        let p = perfis_do_texto("Autismo (F84) com deficiência intelectual associada; TDAH.");
        assert_eq!(p, vec![Perfil::Tea, Perfil::Di, Perfil::Aprendizagem]);
        assert_eq!(versao_indicada(&p), Some("B"));
        assert_eq!(versao_indicada(&[Perfil::Tea, Perfil::Aprendizagem]), Some("A"));
        assert_eq!(versao_indicada(&[]), None);
    }

    #[test]
    fn ler_pei_tira_turma_e_nome_do_caminho_e_resume() {
        let a = ler_pei("TÉCNICO/Prof/PEI/3ª Série B/PEI Estudante Ficticio Um.docx", Ok("Laudo: autismo."));
        assert_eq!((a.turma.as_str(), a.versao.as_str(), a.estudante.as_str()), ("3B", "A", "PEI Estudante Ficticio Um"));
        let b = ler_pei("PEI/3B/PEI Estudante Ficticio Dois.pdf", Err("PDF: conferir à mão"));
        assert!(b.versao.is_empty() && b.observacao.contains("PDF"));
        let c = ler_pei("PEI/2A/PEI Estudante Ficticio Tres.docx", Ok("Laudo: dislexia."));
        let r = resumo(&[a, b, c]);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].turma.as_str(), r[0].c), ("2A", 1));
        assert_eq!((r[1].turma.as_str(), r[1].total, r[1].a, r[1].sem_versao), ("3B", 2, 1, 1));
    }
}
