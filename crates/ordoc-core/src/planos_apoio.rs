//! Planos de RECUPERAÇÃO e de COMPENSAÇÃO DE AUSÊNCIAS por componente e bimestre (25/11/2026), montados só com o
//! escopo-sequência oficial 2026 que vem dentro do app ([`crate::escopo`]): funciona offline, sem modelo de IA, e é
//! o mesmo jeito que a IA do Ordoc usa para responder "faça o plano de recuperação de Redes do 3º bimestre".
//!
//! Nada de estudante aqui: o documento diz O QUE fazer e COMO registrar; quem precisa (nomes, faltas, notas) fica só
//! no Diário de Classe e nas telas do Ordoc no aparelho.
//!
//! Base legal (conferida em 25/11/2026):
//! - LDB (Lei 9.394/1996), art. 24, V, "e": estudos de recuperação, de preferência paralelos ao período letivo; e
//!   art. 24, VI: frequência mínima de 75% do total de horas letivas para aprovação.
//! - Resolução SEDUC 39/2023 (busca ativa): oferta de compensação de ausências e de reposição de conteúdos aos
//!   estudantes com faltas (art. 7º, III, "d") e recuperação da aprendizagem a quem tem frequência irregular (art. 11).
//! - A FORMA da compensação é a do regimento de cada escola (Deliberação CEE 155/2017): o plano deixa isso dito.

use crate::escopo::{self, AulaOficial};

/// Ano do técnico (1 ou 2), como no código do material digital.
fn ano(componente: &str) -> u32 {
    if matches!(componente, "back" | "front" | "bd") {
        2
    } else {
        1
    }
}

/// Código do material digital da aula (SISANO1C2B1S7A1 = SIS, ano 1, C2, bimestre 1, semana 7, aula 1).
pub fn codigo_material(a: &AulaOficial) -> String {
    format!("SISANO{}{}B{}S{}A{}", ano(&a.componente), a.codigo, a.bimestre, a.semana, a.aula)
}

/// As aulas oficiais do componente no bimestre, na ordem (semana, aula).
pub fn aulas(componente: &str, bimestre: u32) -> Vec<&'static AulaOficial> {
    let mut v: Vec<&AulaOficial> = escopo::todas().iter().filter(|a| a.componente == componente && a.bimestre == bimestre).collect();
    v.sort_by_key(|a| (a.semana, a.aula));
    v
}

/// Nome oficial do componente (do escopo).
pub fn nome_componente(componente: &str) -> Option<&'static str> {
    escopo::todas().iter().find(|a| a.componente == componente).map(|a| a.nome.as_str())
}

fn limpa(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Itens sem repetir, na ordem em que aparecem (campos oficiais vêm repetidos aula a aula).
fn unicos<'a>(it: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for s in it {
        let s = limpa(s);
        if !s.is_empty() && !v.contains(&s) {
            v.push(s);
        }
    }
    v
}

/// Cabeçalho comum (escola/turma opcionais: o professor completa no documento se deixar vazio).
fn cabecalho(titulo: &str, componente: &str, bimestre: u32, escola: &str, turma: &str) -> String {
    let nome = nome_componente(componente).unwrap_or(componente);
    let escola = if escola.trim().is_empty() { "________________" } else { escola.trim() };
    let turma = if turma.trim().is_empty() { "________" } else { turma.trim() };
    let bncc = escopo::competencia_bncc(componente);
    format!(
        "# {titulo} — {nome}\n\n\
         **Escola:** {escola} · **Turma:** {turma} · **Bimestre:** {bimestre}º · **Ano letivo:** 2026\n\n\
         **Curso:** Técnico em Desenvolvimento de Sistemas (Ensino Médio Técnico) · **Professor(a):** ________________\n\n\
         **BNCC:** {bncc} · **Fonte:** escopo-sequência oficial 2026 da SEDUC-SP (textos copiados sem alteração)\n\n"
    )
}

/// Plano de RECUPERAÇÃO do bimestre: por unidade, o que retomar (habilidades e objetivos oficiais), as atividades e
/// a nova avaliação. `None` se o componente não tem aulas nesse bimestre.
pub fn plano_recuperacao(componente: &str, bimestre: u32, escola: &str, turma: &str) -> Option<String> {
    let aulas = aulas(componente, bimestre);
    if aulas.is_empty() {
        return None;
    }
    let mut s = cabecalho("Plano de Recuperação", componente, bimestre, escola, turma);
    s.push_str(
        "## Para quem e por quê\n\n\
         Estudantes com aprendizagem abaixo do esperado no bimestre (síntese abaixo do satisfatório ou atividades \
         essenciais não entregues). A lista de estudantes fica no Diário de Classe e no Ordoc, **não neste documento**.\n\n\
         Base: LDB, art. 24, V, \"e\" (recuperação, de preferência paralela); Resolução SEDUC 39/2023, art. 11 \
         (recuperação da aprendizagem de quem tem frequência irregular); regimento da escola (como a nota da \
         recuperação entra na síntese).\n\n",
    );
    s.push_str("## O que será retomado\n\n");
    // agrupa por unidade, na ordem do bimestre
    let mut unidades: Vec<(String, Vec<&AulaOficial>)> = Vec::new();
    for a in &aulas {
        let u = if a.unidade.trim().is_empty() { a.tema.clone() } else { a.unidade.clone() };
        match unidades.iter_mut().find(|(n, _)| *n == u) {
            Some((_, v)) => v.push(a),
            None => unidades.push((u, vec![a])),
        }
    }
    for (i, (unidade, lista)) in unidades.iter().enumerate() {
        s.push_str(&format!("### Unidade {}: {}\n\n", i + 1, limpa(unidade)));
        let hab = unicos(lista.iter().map(|a| a.habilidade_tecnica.as_str()));
        if !hab.is_empty() {
            s.push_str("**Habilidades técnicas (escopo oficial):**\n\n");
            for h in hab.iter().take(6) {
                s.push_str(&format!("- {h}\n"));
            }
            s.push('\n');
        }
        let obj = unicos(lista.iter().map(|a| a.objeto_conhecimento.as_str()));
        if !obj.is_empty() {
            s.push_str(&format!("**Objetos de conhecimento:** {}\n\n", obj.iter().take(6).cloned().collect::<Vec<_>>().join("; ")));
        }
        s.push_str("**Objetivos essenciais a retomar:**\n\n");
        for o in unicos(lista.iter().map(|a| a.objetivo.as_str())).iter().take(8) {
            s.push_str(&format!("- {o}\n"));
        }
        let primeira = lista.first().map(|a| codigo_material(a)).unwrap_or_default();
        let ultima = lista.last().map(|a| codigo_material(a)).unwrap_or_default();
        let pratica = lista.iter().any(|a| a.ch.trim().eq_ignore_ascii_case("P"));
        s.push_str(&format!(
            "\n**Atividades de recuperação desta unidade:**\n\n\
             1. Retomada guiada com o material digital ({primeira} a {ultima}): leitura/explicação dos pontos centrais \
             e exemplos resolvidos em aula ou em plantão.\n\
             2. {}\n\
             3. Verificação curta: 3 perguntas de compreensão sobre os objetivos acima, respondidas com as próprias \
             palavras (correção pela rubrica abaixo).\n\n",
            if pratica {
                "Atividade prática no ambiente de desenvolvimento, com roteiro passo a passo e entrega do arquivo ou print \
                 do resultado (em dupla quando possível)."
            } else {
                "Atividade escrita orientada: resumo esquemático da unidade e resolução de exercícios do material digital."
            }
        ));
    }
    s.push_str(
        "## Nova avaliação (recuperação)\n\n\
         Instrumento NOVO (não repetir a avaliação original): lista curta ou mini-projeto cobrindo os objetivos \
         essenciais de cada unidade acima, com a mesma escala de notas do bimestre.\n\n\
         | Nível | Critério |\n|---|---|\n\
         | Atende (8 a 10) | Explica e aplica o objetivo com as próprias palavras; a prática funciona. |\n\
         | Atende em parte (5 a 7) | Explica ou aplica só parte; a prática tem falhas que ele reconhece. |\n\
         | Ainda não atende (1 a 4) | Resposta vazia, fora do tema ou copiada: nova orientação e nova chance (nunca 0). |\n\n\
         **Como a nota entra na síntese:** conforme o regimento da escola (substitui a síntese quando maior, ou média \
         entre as duas). Registrar no Diário de Classe.\n\n\
         ## Cronograma sugerido\n\n\
         - Semana 1: retomada guiada e atividades das unidades.\n\
         - Semana 2: verificação, nova avaliação e devolutiva individual.\n\n\
         ## Registro\n\n\
         Registrar a recuperação no Diário de Classe (atividade e nota) e comunicar a coordenação. Estudantes com \
         faltas também recebem o Plano de Compensação de Ausências do mesmo bimestre.\n",
    );
    Some(s)
}

/// Plano de COMPENSAÇÃO DE AUSÊNCIAS do bimestre: uma atividade por semana de aula, que compensa as aulas daquela
/// semana em que o estudante faltou. `None` se o componente não tem aulas nesse bimestre.
pub fn plano_compensacao(componente: &str, bimestre: u32, escola: &str, turma: &str) -> Option<String> {
    let aulas = aulas(componente, bimestre);
    if aulas.is_empty() {
        return None;
    }
    let mut s = cabecalho("Plano de Compensação de Ausências", componente, bimestre, escola, turma);
    s.push_str(
        "## Para quem e como funciona\n\n\
         Estudantes com faltas no bimestre neste componente (lista no Diário de Classe e no Ordoc, **não neste \
         documento**). Para cada semana em que faltou, o estudante faz a atividade compensatória daquela semana; cada \
         atividade entregue e aceita compensa as aulas da semana, **na forma prevista no regimento da escola**.\n\n\
         Base: Resolução SEDUC 39/2023, art. 7º, III, \"d\" (oferta de compensação de ausências e reposição dos \
         conteúdos); LDB, art. 24, VI (frequência mínima de 75% do total de horas letivas); regimento escolar \
         (Deliberação CEE 155/2017).\n\n\
         **Prioridade:** quem está perto de 25% de faltas no componente (risco de reprovação por frequência).\n\n\
         ## Atividades por semana\n\n",
    );
    let mut semanas: Vec<u32> = aulas.iter().map(|a| a.semana).collect();
    semanas.dedup();
    for sem in semanas {
        let da_semana: Vec<&&AulaOficial> = aulas.iter().filter(|a| a.semana == sem).collect();
        let n = da_semana.len();
        let titulos = unicos(da_semana.iter().map(|a| a.titulo.as_str()));
        let objetivos = unicos(da_semana.iter().map(|a| a.objetivo.as_str()));
        let codigos: Vec<String> = da_semana.iter().map(|a| codigo_material(a)).collect();
        let pratica = da_semana.iter().any(|a| a.ch.trim().eq_ignore_ascii_case("P"));
        let tema = da_semana.iter().map(|a| limpa(&a.tema)).find(|t| !t.is_empty()).unwrap_or_default();
        s.push_str(&format!(
            "### Semana {sem} ({n} aula{}): {}\n\n",
            if n == 1 { "" } else { "s" },
            if tema.is_empty() { titulos.first().map(String::as_str).unwrap_or("") } else { tema.as_str() }
        ));
        if titulos.len() > 1 {
            s.push_str(&format!("Aulas: {}.\n\n", titulos.join("; ")));
        }
        s.push_str(&format!("**Material:** {}.\n\n**Atividade compensatória:**\n\n", codigos.join(", ")));
        s.push_str("1. Estudar o material digital das aulas da semana (slides e exemplos).\n");
        for (i, o) in objetivos.iter().take(3).enumerate() {
            s.push_str(&format!("{}. Explicar com as próprias palavras, com um exemplo: {o}\n", i + 2));
        }
        let prox = objetivos.len().min(3) + 2;
        if pratica {
            s.push_str(&format!(
                "{prox}. Refazer o exercício prático da semana no ambiente de desenvolvimento e entregar o arquivo ou print \
                 do resultado.\n"
            ));
        }
        s.push_str("\n**Evidência:** entrega pela plataforma (Sala do Futuro/EP) ou caderno, conferida pelo professor.\n\n");
    }
    s.push_str(
        "## Registro\n\n\
         - O professor confere cada entrega e registra a compensação no Diário de Classe, na forma do regimento.\n\
         - A compensação não substitui a busca ativa: faltas seguidas seguem a Resolução SEDUC 39/2023 (comunicar a \
         gestão a partir de 3 faltas consecutivas não justificadas).\n",
    );
    Some(s)
}

/// AULA DE ÚLTIMA HORA ou eventual (25/11/2026, receita `aula-eventual-ultima-hora`): a aula oficial da semana do
/// componente na data, em 45 a 50 minutos, que funciona SEM laboratório (quadro e caderno), com 2 perguntas de saída
/// e o registro pronto para o Diário. `aula_n` = nº da aula na semana (1 se não souber). Offline, sem modelo.
pub fn aula_eventual(componente: &str, data: &str, aula_n: u32) -> Option<String> {
    let (bim, sem) = escopo::semana_estimada_de(componente, data);
    let n = if escopo::aula(componente, bim, sem, aula_n.max(1)).is_some() { aula_n.max(1) } else { 1 };
    let a = escopo::aula(componente, bim, sem, n)?;
    let nome = nome_componente(componente).unwrap_or(componente);
    let codigo = codigo_material(a);
    let pratica = a.ch.trim().eq_ignore_ascii_case("P");
    // "A mesma língua" (receita padrao-pedagogico-seduc): rótulos e texto da planilha oficial, sem mudar uma letra
    let unidade = match (a.codigo_unidade.trim(), a.unidade.trim()) {
        ("", u) => u.to_owned(),
        (c, u) => format!("{c} – {u}"),
    };
    let mut s = format!(
        "# Aula de última hora — {nome}\n\n\
         **Aula {n} (Semana {sem}) – {}. {}** · {}º bimestre · material digital {codigo} · 45 a 50 min\n\n\
         ## Ficha oficial (escopo-sequência 2026)\n\n",
        limpa(&a.tema),
        // "Aula 2: Árvores..." -> "Árvores..." (o número já está no começo), como no registro oficial
        a.titulo.split_once(':').map(|(_, x)| limpa(x)).unwrap_or_else(|| limpa(&a.titulo)),
        bim
    );
    let campos = [
        ("Unidade curricular", format!("{unidade} (aula {})", if pratica { "prática" } else { "teórica" })),
        ("Objetivo da aula", limpa(&a.objetivo)),
        ("Habilidade técnica", limpa(&a.habilidade_tecnica)),
        ("Habilidade socioemocional", limpa(&a.habilidade_socioemocional)),
        ("Objeto de conhecimento", limpa(&a.objeto_conhecimento)),
        ("Competência técnica", limpa(&a.competencia_tecnica)),
        ("BNCC", escopo::competencia_bncc(componente).to_owned()),
    ];
    for (rotulo, valor) in campos {
        if !valor.trim().is_empty() && !valor.trim_start().starts_with('(') {
            s.push_str(&format!("- **{rotulo}:** {valor}\n"));
        }
    }
    s.push_str(&format!(
        "\n**Material digital oficial:** https://aulas-p-epp-cdn.educacao.sp.gov.br/aulas/{codigo}ALUNO.pdf (slides do \
         estudante; abra antes para conferir).\n\n"
    ));
    // verificação da aprendizagem (aspecto 4 do PEC): do objetivo e da habilidade técnica, com a resposta esperada
    let objetivo = limpa(&a.objetivo);
    let tema = primeira_minuscula(&limpa(&a.tema));
    // objeto de conhecimento sem a numeração da planilha ("2. Relacionar..." -> "relacionar...")
    let objeto = {
        let o = limpa(&a.objeto_conhecimento);
        let sem_num = o.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ')' || c == ' ').to_owned();
        primeira_minuscula(if sem_num.is_empty() { &o } else { &sem_num })
    };
    s.push_str(&format!(
        "## Roteiro (Rubrica de Qualidade da Aula, SEDUC 2026)\n\n\
         1. **Abertura (5 min) — objetivo evidente:** diga em uma frase: \"Hoje vamos {}\". Pergunta de partida: \
         \"Onde vocês já viram {tema} num sistema ou no dia a dia?\"\n\
         2. **Explicação dialogada (10 a 15 min):** apresente o objeto de conhecimento com um exemplo no quadro; a cada \
         ideia, uma pergunta curta à turma.\n\
         3. **{} (20 min):** {}\n\
         4. **Verificação da aprendizagem (durante a prática):**\n\
         \x20  - O que você precisa fazer para \"{}\"? *Esperado: os passos do objetivo, com as palavras da aula.*\n\
         \x20  - Explique com as suas palavras: {objeto}. *Esperado: a ideia central do objeto de conhecimento, com um \
         exemplo (confira nos slides do material digital).*\n\
         \x20  - Que erro é comum ao {}? *Esperado: um erro típico e como evitar.*\n\
         5. **Sistematização (5 min):** duas ou três duplas mostram a solução; o professor fecha com a síntese do objetivo \
         no quadro e a turma registra no caderno.\n\n",
        primeira_minuscula(&objetivo),
        if pratica { "Prática em duplas" } else { "Atividade em duplas" },
        if pratica {
            "a aula oficial é prática. Com laboratório, siga o roteiro do material digital; sem laboratório, as duplas \
             fazem no caderno o passo a passo (algoritmo, esquema ou tabela) e testam com um exemplo (teste de mesa)."
        } else {
            "cada dupla resolve no caderno um exemplo para cada ideia do quadro e troca com a dupla ao lado para conferir."
        },
        primeira_minuscula(&objetivo),
        primeira_minuscula(&objetivo)
    ));
    s.push_str(
        "## Adaptação do professor (aula de última hora)\n\n\
         Plano montado pelo Ordoc para quem assume a aula agora: a sequência acima segue o objetivo e a habilidade \
         oficiais; ajuste exemplos e tempos à turma. Semana estimada pela data: confira se a turma está nela.\n\n",
    );
    if let Some(r) = escopo::rascunho(componente, bim, sem, n, false) {
        if let Ok(t) = crate::registro_aula::montar_texto(&r) {
            s.push_str(&format!(
                "## Registro para o Diário de Classe (prévia)\n\nAjuste o \"Desenvolvimento\" ao que de fato aconteceu antes \
                 de lançar (o registro descreve a aula dada).\n\n{t}\n"
            ));
        }
    }
    Some(s)
}

/// "Identificar o fluxo" -> "identificar o fluxo" (para caber em "Hoje vamos ...").
fn primeira_minuscula(s: &str) -> String {
    let t = s.trim().trim_end_matches('.');
    let mut c = t.chars();
    match c.next() {
        Some(p) => p.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Componentes do escopo (ids) na ordem do curso.
pub const COMPONENTES: [&str; 7] = ["logica", "redes", "ageis", "ccm", "back", "front", "bd"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todos_os_componentes_tem_plano_nos_4_bimestres() {
        for c in COMPONENTES {
            for b in 1..=4 {
                let r = plano_recuperacao(c, b, "", "").unwrap_or_else(|| panic!("sem recuperação: {c} {b}"));
                let k = plano_compensacao(c, b, "", "").unwrap_or_else(|| panic!("sem compensação: {c} {b}"));
                assert!(r.contains("Nova avaliação") && r.contains("Resolução SEDUC 39/2023"));
                assert!(k.contains("### Semana") && k.contains("regimento"));
                assert!(r.contains("SISANO") && k.contains("SISANO"));
            }
        }
        assert!(plano_recuperacao("logica", 5, "", "").is_none());
        assert!(plano_compensacao("inexistente", 1, "", "").is_none());
    }

    #[test]
    fn aula_eventual_sai_do_escopo_da_semana() {
        for c in COMPONENTES {
            let t = aula_eventual(c, "2026-11-25", 1).unwrap_or_else(|| panic!("sem aula eventual: {c}"));
            assert!(t.starts_with("# Aula de última hora") && t.contains("SISANO") && t.contains("Registro para o Diário"), "{c}");
            // a mesma língua da planilha oficial e a BNCC (receita padrao-pedagogico-seduc)
            for rotulo in ["**Objetivo da aula:**", "**Habilidade técnica:**", "**BNCC:**", "Verificação da aprendizagem", "Sistematização"] {
                assert!(t.contains(rotulo), "{c}: falta {rotulo}");
            }
            assert!(t.contains("aulas-p-epp-cdn.educacao.sp.gov.br/aulas/SISANO"), "{c}: link do material");
        }
        // aula que não existe na semana cai na 1ª
        assert!(aula_eventual("redes", "2026-11-25", 9).is_some());
        assert!(aula_eventual("inexistente", "2026-11-25", 1).is_none());
    }

    #[test]
    fn cabecalho_e_material_do_escopo() {
        let k = plano_compensacao("redes", 1, "EE Escola Inventada", "2ª X").unwrap();
        assert!(k.contains("**Escola:** EE Escola Inventada · **Turma:** 2ª X · **Bimestre:** 1º"));
        assert!(k.starts_with("# Plano de Compensação de Ausências — Redes"));
        let a = aulas("redes", 1);
        assert_eq!(codigo_material(a[0]), "SISANO1C2B1S1A1");
        // uma seção por semana, na ordem
        let n_semanas = { let mut s: Vec<u32> = a.iter().map(|x| x.semana).collect(); s.dedup(); s.len() };
        assert_eq!(k.matches("### Semana").count(), n_semanas);
    }
}
