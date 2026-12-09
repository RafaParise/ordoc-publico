//! Escopo-sequência oficial 2026 do técnico em Desenvolvimento de Sistemas (texto público da SEDUC, copiado sem
//! mudar das planilhas oficiais por `Aulas Práticas/ferramentas/gerar_plano_semanal.py`): título e objetivo de cada
//! aula, por componente, bimestre e semana. É daqui que o registro de aula sai pronto, sem o professor digitar.
//!
//! Para atualizar: `python exportar_escopo.py crates/ordoc-core/dados/escopo-2026.json` (script na sessão do Claude;
//! lê as planilhas com `gerar_plano_semanal.linhas_oficiais`). Sem dado de estudante.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::registro_aula::{RascunhoRegistro, TarefaDoRegistro};

/// Uma aula oficial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AulaOficial {
    /// logica, redes, ageis, back, front, bd e ccm (Carreira e Competências para o Mercado de Trabalho).
    pub componente: String,
    pub nome: String,
    /// Código do componente no material digital (C1, C2...).
    pub codigo: String,
    pub bimestre: u32,
    pub semana: u32,
    /// Nº da aula na semana (1, 2, 3...).
    pub aula: u32,
    pub tema: String,
    pub titulo: String,
    pub objetivo: String,
    // 21/11/2026: as demais colunas oficiais da planilha, sem mudar (`ferramentas/exportar_escopo.py`)
    #[serde(default)]
    pub unidade: String,
    #[serde(default)]
    pub codigo_unidade: String,
    /// "T" (teórica) ou "P" (prática).
    #[serde(default)]
    pub ch: String,
    #[serde(default)]
    pub competencia_tecnica: String,
    #[serde(default)]
    pub competencias_socioemocionais: String,
    #[serde(default)]
    pub habilidade_tecnica: String,
    #[serde(default)]
    pub habilidade_socioemocional: String,
    #[serde(default)]
    pub objeto_conhecimento: String,
}

/// Competência geral da BNCC a que o componente se liga (o técnico de Desenvolvimento de Sistemas trabalha a cultura
/// digital; Carreira, o mundo do trabalho e o projeto de vida). Nomes oficiais das 10 competências gerais da BNCC.
pub fn competencia_bncc(componente: &str) -> &'static str {
    if componente == "ccm" {
        "Competência Geral 6 – Trabalho e projeto de vida"
    } else {
        "Competência Geral 5 – Cultura digital"
    }
}

/// O "Desenvolvimento" padrão do registro, pela carga da aula (teórica ou prática) e seguindo a Rubrica de Qualidade
/// da Aula da SEDUC (objetivo evidente, verificação da aprendizagem, sistematização). É ponto de partida: o professor
/// edita para o que de fato aconteceu antes do "sim".
pub fn desenvolvimento_padrao(componente: &str, ch: &str) -> String {
    desenvolvimento_natural(componente, ch, 0)
}

/// O "Desenvolvimento:" do registro em linguagem de gente (pedido do Rafael, 28/11/2026: "linguagem mais natural
/// humana"): relato curto em primeira pessoa, com os mesmos pontos da Rubrica de Qualidade da Aula (objetivo
/// apresentado; pause e responda na teórica ou acompanhamento das duplas na prática; fechamento). Três versões que
/// se revezam pela `variante` (semana e aula), para os registros não saírem iguais dia após dia. É ponto de partida:
/// o professor ajusta ao que de fato aconteceu antes do "sim".
pub fn desenvolvimento_natural(componente: &str, ch: &str, variante: u32) -> String {
    let ccm = componente == "ccm";
    let v = variante % 3;
    let texto = if ch.trim().eq_ignore_ascii_case("P") {
        let lugar = if ccm { "com situações do mundo do trabalho" } else { "no ambiente de desenvolvimento" };
        match v {
            0 => format!(
                "Comecei a aula apresentando o objetivo e o que a turma ia fazer. Os estudantes fizeram a atividade prática {lugar}, em duplas, seguindo o roteiro. Passei pelas duplas acompanhando o andamento e tirando dúvidas; as mais comuns retomei com a turma toda. No fim, algumas duplas mostraram as soluções e fechamos juntos o que foi aprendido."
            ),
            1 => format!(
                "Abri a aula explicando o objetivo e mostrando um exemplo do que seria feito. Depois a turma trabalhou em duplas na prática {lugar}, com roteiro. Acompanhei cada dupla, ajudei quem travou e pedi que explicassem o que estavam fazendo. Terminamos com a apresentação das soluções e um resumo do conteúdo."
            ),
            _ => format!(
                "Retomei rapidamente a aula anterior e apresentei o objetivo de hoje. A atividade foi prática, em duplas, {lugar}, seguindo um roteiro passo a passo. Circulei pela sala acompanhando as duplas e corrigindo os erros na hora. No encerramento, comparamos as soluções e anotamos as conclusões principais."
            ),
        }
    } else {
        let exemplos = if ccm { "com exemplos do mundo do trabalho" } else { "com exemplos no ambiente de desenvolvimento" };
        match v {
            0 => format!(
                "Comecei apresentando o objetivo da aula e conversando com a turma sobre o tema. A explicação foi dialogada, {exemplos}, com perguntas ao longo da aula para conferir se todos estavam acompanhando (pause e responda). No fim, retomamos juntos os pontos principais."
            ),
            1 => format!(
                "Abri a aula com o objetivo e uma pergunta para saber o que a turma já conhecia do tema. Desenvolvi o conteúdo de forma dialogada, {exemplos}, parando em alguns momentos para os estudantes responderem e tirarem dúvidas. Fechamos com uma síntese do que foi visto."
            ),
            _ => format!(
                "Apresentei o objetivo da aula e liguei o tema ao que já tínhamos estudado. Expliquei o conteúdo {exemplos} e fiz perguntas de verificação durante a explicação. No fim, a turma ajudou a montar um resumo do que foi aprendido."
            ),
        }
    };
    format!("Desenvolvimento: {texto}")
}

static ESCOPO: LazyLock<Vec<AulaOficial>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../dados/escopo-2026.json")).unwrap_or_default());

/// Todas as aulas oficiais embutidas.
pub fn todas() -> &'static [AulaOficial] {
    &ESCOPO
}

fn normalizar(s: &str) -> String {
    crate::relatorio_aluno::normalizar(s)
}

/// Componente do escopo a partir do nome da disciplina como a SED ou o Diário escrevem.
pub fn componente_da_disciplina(disciplina: &str) -> Option<&'static str> {
    let d = normalizar(disciplina);
    let tem = |t: &str| d.contains(t);
    if tem("carreira") || tem("mercado de trabalho") {
        Some("ccm")
    } else if tem("logica") {
        Some("logica")
    } else if tem("redes") {
        Some("redes")
    } else if tem("processos") || tem("ageis") || tem("metodologia") {
        Some("ageis")
    } else if tem("back") {
        Some("back")
    } else if tem("front") {
        Some("front")
    } else if tem("banco de dados") || tem("modelagem") {
        Some("bd")
    } else {
        None
    }
}

/// Ano do técnico (1 ou 2) de cada componente: vai no código do material digital (SISANO1...).
fn ano_do_componente(c: &str) -> u32 {
    if matches!(c, "back" | "front" | "bd") {
        2
    } else {
        1
    }
}

/// Semanas que o componente tem no bimestre (para os botões ◀ ▶).
pub fn semanas(componente: &str, bimestre: u32) -> Vec<u32> {
    let mut v: Vec<u32> = todas().iter().filter(|a| a.componente == componente && a.bimestre == bimestre).map(|a| a.semana).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Quantas aulas a semana tem.
pub fn aulas_na_semana(componente: &str, bimestre: u32, semana: u32) -> u32 {
    // 07/12/2026: semana depois do fim do escopo = as aulas da semana que ela retoma (continuidade)
    let semana = semana_retomada(componente, bimestre, semana).unwrap_or(semana);
    let n = todas().iter().filter(|a| a.componente == componente && a.bimestre == bimestre && a.semana == semana).count();
    u32::try_from(n).unwrap_or(0)
}

/// CONTINUIDADE (07/12/2026, pedido do Rafael: "crie registros dando continuidade do que já estava sendo passado"):
/// o escopo de um componente pode acabar antes do bimestre (a CCM termina na S24 com "Encerramento", a Lógica segue
/// até a S26). Para a semana `semana` DEPOIS da última oficial, devolve a semana oficial que ela retoma: da mais
/// recente para trás (1ª semana além = penúltima, 2ª = antepenúltima...), em ciclo. Dentro do escopo = `None`.
pub fn semana_retomada(componente: &str, bimestre: u32, semana: u32) -> Option<u32> {
    let v = semanas(componente, bimestre);
    let ultima = *v.last()?;
    if semana <= ultima || v.len() < 2 {
        return None;
    }
    let anteriores = &v[..v.len() - 1]; // a última (encerramento) não se repete
    let k = usize::try_from(semana - ultima - 1).ok()? % anteriores.len();
    anteriores.get(anteriores.len() - 1 - k).copied()
}

/// A aula oficial pedida.
pub fn aula(componente: &str, bimestre: u32, semana: u32, aula: u32) -> Option<&'static AulaOficial> {
    todas().iter().find(|a| a.componente == componente && a.bimestre == bimestre && a.semana == semana && a.aula == aula)
}

/// Semana do 4º bimestre de 2026 pelo calendário (16/11/2026, segunda-feira, foi a S24 da maioria das turmas).
/// É só o ponto de partida: a turma pode estar atrasada (a 2ª C de Redes estava na S21) e o professor ajusta.
pub fn semana_estimada(data: &str) -> (u32, u32) {
    let semanas_b4 = semanas("logica", 4);
    let (min, max) = (semanas_b4.first().copied().unwrap_or(21), semanas_b4.last().copied().unwrap_or(30));
    let dias = match (crate::presenca_professor::dia_juliano(data), crate::presenca_professor::dia_juliano("2026-11-16")) {
        (Ok(d), Ok(base)) => d - base,
        _ => 0,
    };
    let s = 24 + dias.div_euclid(7);
    let s = u32::try_from(s.clamp(i64::from(min), i64::from(max))).unwrap_or(24);
    (4, s)
}

/// Semana do 4º bimestre para UM componente: cada um numera as semanas do bimestre do seu jeito (a Lógica começa
/// na S21, a CCM na S19), mas o bimestre começa no mesmo dia para todos. Vale a mesma posição dentro do bimestre.
pub fn semana_estimada_de(componente: &str, data: &str) -> (u32, u32) {
    let (bim, s_logica) = semana_estimada(data);
    let base = semanas("logica", 4);
    let proprias = semanas(componente, 4);
    let (Some(primeira), false) = (base.first().copied(), proprias.is_empty()) else { return (bim, s_logica) };
    let pos = usize::try_from(s_logica.saturating_sub(primeira)).unwrap_or(0).min(proprias.len() - 1);
    (bim, proprias[pos])
}

/// Prefixo do código do material digital da semana (ex.: `SISANO1C2B4S24`): o item da seção "Material Digital"
/// que começa com ele é o da semana; marcar envia a Tarefa SP.
pub fn prefixo_material(componente: &str, bimestre: u32, semana: u32) -> Option<String> {
    // a CCM não é do eixo SIS e o código do material dela ainda não foi conferido na plataforma: sem Tarefa SP
    if componente == "ccm" {
        return None;
    }
    let codigo = todas().iter().find(|a| a.componente == componente)?.codigo.clone();
    Some(format!("SISANO{}{codigo}B{bimestre}S{semana}", ano_do_componente(componente)))
}

/// Rascunho do registro pronto para conferir: aula oficial, Tarefa SP (se `enviar_tarefa`) e as ocorrências.
pub fn rascunho(componente: &str, bimestre: u32, semana: u32, n_aula: u32, enviar_tarefa: bool) -> Option<RascunhoRegistro> {
    let a = aula(componente, bimestre, semana, n_aula)?;
    Some(RascunhoRegistro {
        aula: n_aula,
        semana,
        tema: a.tema.clone(),
        titulo: a.titulo.clone(),
        objetivo: a.objetivo.clone(),
        unidade: match (a.codigo_unidade.trim(), a.unidade.trim()) {
            ("", u) => u.to_owned(),
            (c, u) => format!("{c} – {u}"),
        },
        carga: match a.ch.trim() {
            "P" => "prática".to_owned(),
            "T" => "teórica".to_owned(),
            _ => String::new(),
        },
        habilidade_tecnica: a.habilidade_tecnica.clone(),
        habilidade_socioemocional: a.habilidade_socioemocional.clone(),
        objeto_conhecimento: a.objeto_conhecimento.clone(),
        bncc: competencia_bncc(componente).to_owned(),
        desenvolvimento: desenvolvimento_natural(componente, &a.ch, semana * 5 + n_aula),
        fixacao: String::new(),
        tarefa: prefixo_material(componente, bimestre, semana).map(|m| TarefaDoRegistro { material: m, enviar: enviar_tarefa }),
        ocorrencias: Vec::new(),
        incluir_ocorrencias: false,
    })
}

/// O rascunho da aula oficial ou, depois do fim do escopo, o de CONTINUIDADE: a aula de mesmo número da semana
/// retomada (`semana_retomada`), com tema, título e objetivo marcados como retomada, sem Tarefa SP (não há material
/// novo). O texto continua começando por "Aula N (Semana S)" com a semana pedida, para a sequência seguir sozinha.
/// Sempre vai para a prévia: o professor confere e dá o Sim, como em todo registro.
pub fn rascunho_ou_continuidade(componente: &str, bimestre: u32, semana: u32, n_aula: u32, enviar_tarefa: bool) -> Option<RascunhoRegistro> {
    if let Some(r) = rascunho(componente, bimestre, semana, n_aula, enviar_tarefa) {
        return Some(r);
    }
    let retomada = semana_retomada(componente, bimestre, semana)?;
    let ultima = semanas(componente, bimestre).last().copied().unwrap_or(retomada);
    let mut r = rascunho(componente, bimestre, retomada, n_aula, false).or_else(|| rascunho(componente, bimestre, retomada, 1, false))?;
    let titulo = r.titulo.split_once(": ").map_or(r.titulo.as_str(), |(_, t)| t).to_owned();
    r.tema = format!("Continuidade depois do fim do escopo (S{ultima}): retomada da Semana {retomada} - {}", r.tema);
    r.titulo = format!("Aula {n_aula}: Retomada - {titulo}");
    r.objetivo = format!("Retomar e aplicar o que foi trabalhado: {}", primeira_minuscula_local(&r.objetivo));
    r.aula = n_aula;
    r.semana = semana;
    r.tarefa = None;
    Some(r)
}

fn primeira_minuscula_local(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|p| p.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Rótulo curto da turma para os botões: "2ª SÉRIE C" / "2ª Serie C" -> "2ª C".
pub fn turma_curta(turma: &str) -> String {
    // A SED escreve "6082 - DESENVOLVIMENTO DE SISTEMAS - 2ª SERIE C MANHA ANUAL" (o 6082 é o código do curso):
    // vale o número colado em "série"/"ano" e a letra logo depois.
    let n = normalizar(turma);
    let partes: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let achado = partes.iter().position(|p| *p == "serie" || *p == "ano").and_then(|i| {
        let serie = partes.get(i.checked_sub(1)?)?.chars().next().filter(char::is_ascii_digit)?;
        let letra = partes.get(i + 1).filter(|p| p.len() == 1 && p.chars().all(|c| c.is_ascii_alphabetic()))?;
        Some(format!("{serie}ª {}", letra.to_uppercase()))
    });
    achado.unwrap_or_else(|| turma.trim().to_owned())
}

/// Lê um número logo depois de `prefixo` (sem espaços): "S24A3" com prefixo 'S' -> 24.
fn numero_depois(t: &str, prefixo: char) -> Option<(u32, &str)> {
    let r = t.strip_prefix(prefixo)?;
    let fim = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
    let n = r[..fim].parse().ok()?;
    Some((n, &r[fim..]))
}

/// Aula oficial pelo código do material digital no texto ("... SISANO1C2B4S24A1 ...", com ou sem a aula; sem a
/// aula, a 1ª da semana). Só o eixo SIS (a CCM não tem código conferido).
pub fn aula_pelo_codigo(texto: &str) -> Option<&'static AulaOficial> {
    let t = texto.to_uppercase();
    let r = &t[t.find("SISANO")? + "SISANO".len()..];
    let fim_ano = r.find(|c: char| !c.is_ascii_digit())?;
    let ano: u32 = r[..fim_ano].parse().ok()?;
    let (c, r) = numero_depois(&r[fim_ano..], 'C')?;
    let (b, r) = numero_depois(r, 'B')?;
    let (s, r) = numero_depois(r, 'S')?;
    let a = numero_depois(r, 'A').map(|(a, _)| a).unwrap_or(1);
    let codigo = format!("C{c}");
    todas().iter().find(|x| {
        ano_do_componente(&x.componente) == ano && x.codigo.eq_ignore_ascii_case(&codigo) && x.bimestre == b && x.semana == s && x.aula == a
    })
}

/// Aula oficial de uma TAREFA de plataforma (pedido de 25/11/2026: a correção usa a habilidade e o objetivo
/// oficiais): pelo código do material no título ou, sem ele, pela disciplina + "SxxAy" do título
/// ("Registro da Aula (S24A3)" em "Redes de Computadores ... – 4º Bimestre"). `None` se não houver certeza.
pub fn aula_da_tarefa(disciplina: &str, titulo: &str) -> Option<&'static AulaOficial> {
    if let Some(a) = aula_pelo_codigo(titulo) {
        return Some(a);
    }
    let comp = componente_da_disciplina(disciplina)?;
    let t = titulo.to_uppercase();
    // procura "S<num>A<num>" em qualquer ponto do título
    let mut resto = t.as_str();
    while let Some(i) = resto.find('S') {
        let cand = &resto[i..];
        if let Some((s, r)) = numero_depois(cand, 'S') {
            if let Some((a, _)) = numero_depois(r, 'A') {
                let achadas: Vec<&AulaOficial> = todas().iter().filter(|x| x.componente == comp && x.semana == s && x.aula == a).collect();
                // semana repetida em dois bimestres seria ambígua: sem certeza, nada
                return (achadas.len() == 1).then(|| achadas[0]);
            }
        }
        resto = &resto[i + 1..];
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn desenvolvimento_em_linguagem_natural_e_com_a_rubrica() {
        let mut vistos = std::collections::HashSet::new();
        for ch in ["P", "T"] {
            for v in 0..3 {
                let t = desenvolvimento_natural("redes", ch, v);
                assert!(t.starts_with("Desenvolvimento: "), "{t}");
                assert!(t.contains("objetivo"), "objetivo apresentado: {t}");
                assert!(!t.contains("  ") && !t.contains(';') || ch == "P", "sem jargão de lista: {t}");
                if ch == "P" {
                    assert!(t.contains("duplas"), "acompanhamento das duplas: {t}");
                } else {
                    assert!(t.contains("pergunta"), "verificação (pause e responda): {t}");
                }
                assert!(t.chars().count() < 450, "curto: {} caracteres", t.chars().count());
                assert!(vistos.insert(t), "as três versões são diferentes");
            }
        }
        assert!(desenvolvimento_natural("ccm", "T", 0).contains("mundo do trabalho"));
        assert_eq!(desenvolvimento_padrao("redes", "T"), desenvolvimento_natural("redes", "T", 0));
    }

    #[test]
    fn aula_da_tarefa_pelo_codigo_e_pela_disciplina() {
        let redes = aula("redes", 4, 25, 1).expect("redes S25A1 no escopo");
        let cod = super::super::planos_apoio::codigo_material(redes);
        let por_codigo = aula_pelo_codigo(&format!("Tarefa fictícia {cod} - retomada")).expect("pelo código");
        assert_eq!((por_codigo.componente.as_str(), por_codigo.semana, por_codigo.aula), ("redes", 25, 1));
        let por_titulo = aula_da_tarefa("Redes de Computadores e Segurança da Informação na Nuvem – 4º Bimestre", "Registro da Aula (S25A1)")
            .expect("pela disciplina");
        assert_eq!(por_titulo.objetivo, redes.objetivo);
        assert!(aula_da_tarefa("Disciplina que não existe", "Registro da Aula (S25A1)").is_none());
        assert!(aula_da_tarefa("Redes de Computadores – 4º Bimestre", "Tarefa sem código").is_none());
    }

    #[test]
    fn escopo_embutido_tem_os_seis_componentes() {
        assert!(todas().len() > 400, "{}", todas().len());
        for c in ["logica", "redes", "ageis", "back", "front", "bd"] {
            assert!(!semanas(c, 4).is_empty(), "{c}");
        }
    }

    #[test]
    fn disciplina_da_sed_vira_componente() {
        assert_eq!(componente_da_disciplina("LÓGICA E LINGUAGEM DE PROGRAMAÇÃO"), Some("logica"));
        assert_eq!(componente_da_disciplina("Redes e Segurança da Informação na Nuvem"), Some("redes"));
        assert_eq!(componente_da_disciplina("PROCESSOS DE DESENVOLVIMENTO DE SOFTWARE E METODOLOGIAS ÁGEIS"), Some("ageis"));
        assert_eq!(componente_da_disciplina("Programação Back-End"), Some("back"));
        assert_eq!(componente_da_disciplina("MODELAGEM E DESENVOLVIMENTO DE BANCO DE DADOS"), Some("bd"));
        assert_eq!(componente_da_disciplina("MATEMÁTICA"), None);
        assert_eq!(componente_da_disciplina("CARREIRA E COMPETÊNCIAS PARA O MERCADO DE TRABALHO"), Some("ccm"));
    }

    #[test]
    fn semana_material_e_rascunho() {
        assert_eq!(semana_estimada("2026-11-18"), (4, 24));
        assert_eq!(semana_estimada("2026-11-24").1, 25);
        assert_eq!(prefixo_material("redes", 4, 24).as_deref(), Some("SISANO1C2B4S24"));
        let r = rascunho("redes", 4, 24, 1, true).unwrap();
        let t = crate::registro_aula::montar_texto(&r).unwrap();
        assert!(t.starts_with("Aula 1 (Semana 24)") && t.contains("Tarefa SP"), "{t}");
        assert!(aulas_na_semana("redes", 4, 24) >= 2);
    }

    #[test]
    fn ccm_tem_a_semana_dela_e_registro_sem_tarefa_sp() {
        // 18/11/2026 = 4ª semana do 4º bimestre: S24 da Lógica e S22 da CCM (Ferramentas de Controle Financeiro)
        assert_eq!(semana_estimada_de("logica", "2026-11-18"), (4, 24));
        assert_eq!(semana_estimada_de("ccm", "2026-11-18"), (4, 22));
        assert_eq!(semanas("ccm", 4), vec![19, 20, 21, 22, 23, 24]);
        assert_eq!(prefixo_material("ccm", 4, 22), None);
        let r = rascunho("ccm", 4, 22, 3, true).unwrap();
        assert!(r.titulo.contains("Dívidas") && r.tarefa.is_none(), "{}", r.titulo);
    }

    #[test]
    fn continuidade_depois_do_fim_do_escopo() {
        // a CCM acaba na S24 (Encerramento); a 1ª semana além retoma a S23, a 2ª a S22, sem Tarefa SP
        assert_eq!(semana_retomada("ccm", 4, 24), None);
        assert_eq!(semana_retomada("ccm", 4, 25), Some(23));
        assert_eq!(semana_retomada("ccm", 4, 26), Some(22));
        assert_eq!(semana_retomada("ccm", 4, 30), Some(23)); // ciclo pelas 5 semanas anteriores
        assert_eq!(aulas_na_semana("ccm", 4, 25), aulas_na_semana("ccm", 4, 23));
        assert!(rascunho("ccm", 4, 25, 1, true).is_none());
        let r = rascunho_ou_continuidade("ccm", 4, 25, 2, true).unwrap();
        assert!(r.tema.starts_with("Continuidade") && r.tema.contains("Semana 23") && r.tarefa.is_none(), "{}", r.tema);
        assert!(r.titulo.starts_with("Aula 2: Retomada - ") && r.objetivo.starts_with("Retomar e aplicar"), "{}", r.titulo);
        let t = crate::registro_aula::montar_texto(&r).unwrap();
        assert!(t.starts_with("Aula 2 (Semana 25)"), "{t}");
        // dentro do escopo nada muda
        assert_eq!(rascunho_ou_continuidade("ccm", 4, 24, 3, false), rascunho("ccm", 4, 24, 3, false));
    }

    #[test]
    fn turma_curta_para_os_botoes() {
        assert_eq!(turma_curta("2ª SÉRIE C"), "2ª C");
        assert_eq!(turma_curta("3ª Serie B"), "3ª B");
        assert_eq!(turma_curta("1ª SÉRIE A - TÉCNICO"), "1ª A");
        // formato real da SED (18/11/2026), com o código do curso na frente
        assert_eq!(turma_curta("6082 - DESENVOLVIMENTO DE SISTEMAS - 2ª SERIE C MANHA ANUAL"), "2ª C");
        assert_eq!(turma_curta("6082 - DESENVOLVIMENTO DE SISTEMAS - 3ª SERIE B MANHA ANUAL"), "3ª B");
    }
}
