//! Relatório de acompanhamento de UM estudante (pedido do professor em 17/11/2026: "um relatório sobre tudo o que
//! ele fez na plataforma ou não; é uma coisa que professores precisam").
//!
//! Montado SÓ no aparelho do professor, a partir do que o Ordoc já leu das plataformas (o mesmo retrato do Painel do
//! aluno: EP por disciplina e Tarefa SP). Nada aqui inventa dado: o que não foi lido aparece como "não lido" com o
//! motivo, e a frequência só entra quando veio do Diário. O texto sai pronto para colar (documento, e-mail,
//! conversa com a coordenação ou com os responsáveis).
//!
//! Situação geral (mesma régua do motor de alertas, `alert_rules`):
//! - **Crítico:** faltas a partir de 20% e nenhuma entrega cobrável;
//! - **Atenção:** uma das duas, ou atividade por fazer/reenviar;
//! - **Em dia:** nada por fazer, nada para reenviar, faltas abaixo de 20%.

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::portal_aluno::{montar_painel, Bandeira, EntradaPainel, PainelAluno, TipoItem};

/// De onde veio cada parte (a leitura que falhou aparece no relatório, nunca some calada).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FonteRelatorio {
    /// "Plataforma EP", "Tarefa SP", "Diário de Classe (frequência)".
    pub nome: String,
    pub lida: bool,
    /// "lida em 17/11/2026 10:40" ou o motivo de não ter sido lida.
    pub detalhe: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntradaRelatorio {
    pub nome_completo: String,
    pub turma: String,
    #[serde(default)]
    pub escola: String,
    /// "17/11/2026 10:45"
    pub gerado_em: String,
    pub painel: EntradaPainel,
    #[serde(default)]
    pub fontes: Vec<FonteRelatorio>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecaoRelatorio {
    pub titulo: String,
    pub linhas: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelatorioAluno {
    pub titulo: String,
    /// "Em dia", "Atenção" ou "Crítico".
    pub situacao: String,
    pub motivo: String,
    pub entregues: usize,
    pub cobraveis: usize,
    pub por_fazer: usize,
    pub reenviar: usize,
    pub secoes: Vec<SecaoRelatorio>,
    /// O documento inteiro em texto simples (para copiar e colar).
    pub texto: String,
    /// Nome não encontrado: nomes PARECIDOS da turma (Thyago ~ Thiago) para o professor tocar no certo. Só na tela
    /// do app: nunca no documento, na telemetria nem fora do aparelho.
    #[serde(default)]
    pub parecidos: Vec<String>,
}

/// Forma "sonora" de uma palavra para sugerir parecidos: y->i, ph->f, th->t, h mudo, letras dobradas, sem acento.
fn soar(p: &str) -> String {
    let p = p.replace('y', "i").replace("ph", "f").replace("th", "t").replace("ch", "x").replace('w', "v").replace('k', "c");
    let p: String = p.chars().enumerate().filter(|(i, c)| !(*c == 'h' && *i > 0) && !(*c == 'h' && *i == 0)).map(|(_, c)| c).collect();
    let mut s = String::new();
    for c in p.chars() {
        if !s.ends_with(c) {
            s.push(c);
        }
    }
    s
}

fn distancia(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut ant: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut atual = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let custo = usize::from(ca != cb);
            atual.push((ant[j] + custo).min(ant[j + 1] + 1).min(atual[j] + 1));
        }
        ant = atual;
    }
    ant[b.len()]
}

fn palavra_parecida(a: &str, b: &str) -> bool {
    let (sa, sb) = (soar(a), soar(b));
    sa == sb || (sa.chars().count() >= 4 && distancia(&sa, &sb) <= 1)
}

/// Até 5 nomes da lista em que alguma palavra da busca "soa" igual a uma palavra do nome, os que batem mais primeiro.
pub fn parecidos(busca: &str, nomes: &[String]) -> Vec<String> {
    let b: Vec<String> = normalizar(busca).split(' ').filter(|p| p.len() >= 3).map(str::to_owned).collect();
    let mut nota: Vec<(usize, &String)> = nomes
        .iter()
        .map(|n| {
            let ps: Vec<String> = normalizar(n).split(' ').map(str::to_owned).collect();
            (b.iter().filter(|q| ps.iter().any(|p| palavra_parecida(q, p))).count(), n)
        })
        .filter(|(k, _)| *k > 0)
        .collect();
    nota.sort_by(|x, y| y.0.cmp(&x.0).then_with(|| x.1.cmp(y.1)));
    nota.into_iter().take(5).map(|(_, n)| n.clone()).collect()
}

fn num(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn pct(a: usize, b: usize) -> String {
    match (a * 100 + b / 2).checked_div(b) {
        Some(p) => format!("{p}%"),
        None => "-".into(),
    }
}

fn curto(t: &str, max: usize) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    match t.char_indices().nth(max) {
        Some((i, _)) => format!("{}...", &t[..i]),
        None => t,
    }
}

fn simbolo(b: Bandeira) -> &'static str {
    match b {
        Bandeira::Verde => "[feito]",
        Bandeira::Amarela => "[reenviar]",
        Bandeira::Vermelha => "[não fez]",
        Bandeira::Cinza => "[não liberada]",
    }
}

fn situacao_geral(p: &PainelAluno, entregues: usize, cobraveis: usize) -> (&'static str, String) {
    let faltas_altas: Vec<String> = p
        .materias
        .iter()
        .filter_map(|m| m.faltas.as_ref().filter(|f| f.percentual >= 20.0).map(|f| format!("{} ({}%)", m.nome, num(f.percentual))))
        .collect();
    let sem_entrega = cobraveis > 0 && entregues == 0;
    if !faltas_altas.is_empty() && sem_entrega {
        return ("Crítico", format!("faltas a partir de 20% em {} e nenhuma entrega", faltas_altas.join(", ")));
    }
    let mut motivos = Vec::new();
    if sem_entrega {
        motivos.push("nenhuma entrega até agora".to_owned());
    }
    if !faltas_altas.is_empty() {
        motivos.push(format!("faltas a partir de 20% em {}", faltas_altas.join(", ")));
    }
    if p.vermelhos > 0 && !sem_entrega {
        motivos.push(format!("{} atividade(s) por fazer", p.vermelhos));
    }
    if p.amarelos > 0 {
        motivos.push(format!("{} atividade(s) para reenviar", p.amarelos));
    }
    if motivos.is_empty() {
        ("Em dia", "nada por fazer nem para reenviar nas plataformas lidas".into())
    } else {
        ("Atenção", motivos.join("; "))
    }
}

/// Monta o relatório. Erra só com dado inválido (nota fora da escala, número longo onde não devia).
pub fn montar_relatorio(e: &EntradaRelatorio) -> Result<RelatorioAluno> {
    let p = montar_painel(&e.painel)?;
    let cobravel = |t: TipoItem| matches!(t, TipoItem::RegistroAula | TipoItem::TarefaSp | TipoItem::Outro);
    let (mut entregues, mut cobraveis) = (0usize, 0usize);
    for m in &p.materias {
        for i in m.itens.iter().filter(|i| cobravel(i.tipo) && i.bandeira != Bandeira::Cinza) {
            cobraveis += 1;
            if matches!(i.bandeira, Bandeira::Verde | Bandeira::Amarela) {
                entregues += 1;
            }
        }
    }
    let (situacao, motivo) = situacao_geral(&p, entregues, cobraveis);
    let mut secoes = Vec::new();

    // 1. Identificação e fontes
    let mut id = vec![
        format!("Estudante: {}", e.nome_completo.trim()),
        format!("Turma: {}", e.turma.trim()),
    ];
    if !e.escola.trim().is_empty() {
        id.push(format!("Escola: {}", e.escola.trim()));
    }
    id.push(format!("Gerado em: {}", e.gerado_em.trim()));
    for f in &e.fontes {
        id.push(format!("{}: {}", f.nome, if f.lida { f.detalhe.clone() } else { format!("NÃO LIDA ({})", f.detalhe) }));
    }
    secoes.push(SecaoRelatorio { titulo: "Identificação".into(), linhas: id });

    // 2. Situação geral
    let mut geral = vec![
        format!("Situação: {situacao} ({motivo})."),
        format!("Atividades cobráveis entregues: {entregues} de {cobraveis} ({}).", pct(entregues, cobraveis)),
        format!("Por fazer: {}. Para reenviar: {}.", p.vermelhos, p.amarelos),
    ];
    let pr: Vec<_> = p.materias.iter().flat_map(|m| m.itens.iter()).filter(|i| i.tipo == TipoItem::PauseResponda).collect();
    if !pr.is_empty() {
        let feitos = pr.iter().filter(|i| i.bandeira == Bandeira::Verde).count();
        geral.push(format!("Pause e Responda feitos: {feitos} de {}.", pr.len()));
    }
    secoes.push(SecaoRelatorio { titulo: "Situação geral".into(), linhas: geral });

    // 3. Por disciplina
    for m in &p.materias {
        let mut l = Vec::new();
        let total = m.itens.iter().filter(|i| i.bandeira != Bandeira::Cinza).count();
        let mut cab = format!("Feitas {} de {} liberadas", m.verdes + m.amarelos, total);
        if let Some(x) = m.media_avaliadas {
            cab.push_str(&format!("; média das avaliadas {}", num(x)));
        }
        if let Some(x) = m.media_estimada {
            cab.push_str(&format!("; estimativa contando o que falta {}", num(x)));
        }
        l.push(format!("{cab}."));
        if let Some(f) = &m.faltas {
            l.push(format!("Frequência: {}", f.texto));
        }
        for i in &m.itens {
            let mut t = format!("{} ", simbolo(i.bandeira));
            if !i.codigo.is_empty() && !i.titulo.contains(&i.codigo) {
                t.push_str(&format!("{} ", i.codigo));
            }
            t.push_str(&curto(&i.titulo, 120));
            t.push_str(&format!(": {}", i.situacao));
            if !i.nota.is_empty() {
                t.push_str(&format!(" ({})", i.nota));
            }
            if !i.avaliacao.is_empty() {
                t.push_str(&format!(". Avaliação: \"{}\"", curto(&i.avaliacao, 240)));
            }
            l.push(t);
        }
        secoes.push(SecaoRelatorio { titulo: m.nome.clone(), linhas: l });
    }

    // 4. Frequência
    if p.materias.iter().all(|m| m.faltas.is_none()) {
        secoes.push(SecaoRelatorio {
            titulo: "Frequência".into(),
            linhas: vec!["Não lida pelo Ordoc (o Diário de Classe ainda não está ligado): confira no Diário antes de concluir.".into()],
        });
    }

    // 5. O que falta
    let mut falta = Vec::new();
    for m in &p.materias {
        for i in m.itens.iter().filter(|i| matches!(i.bandeira, Bandeira::Vermelha | Bandeira::Amarela)) {
            let o_que = if i.bandeira == Bandeira::Amarela { "reenviar" } else { "fazer" };
            let link = if i.link.is_empty() { String::new() } else { format!(" — {}", i.link) };
            falta.push(format!("{}: {o_que} {}{link}", m.nome, curto(&i.titulo, 120)));
        }
    }
    if falta.is_empty() {
        falta.push("Nada pendente nas plataformas lidas.".into());
    }
    secoes.push(SecaoRelatorio { titulo: "O que falta para regularizar".into(), linhas: falta });

    // 6. Espaço do professor
    secoes.push(SecaoRelatorio {
        titulo: "Encaminhamentos e observações do professor".into(),
        linhas: vec!["(contatos feitos, com quem, quando; combinados e prazos)".into(), String::new(), String::new()],
    });

    let titulo = "Relatório de acompanhamento do estudante".to_owned();
    let mut texto = format!("{}\n", titulo.to_uppercase());
    for s in &secoes {
        texto.push_str(&format!("\n{}\n", s.titulo.to_uppercase()));
        for l in &s.linhas {
            if l.is_empty() {
                texto.push_str("____________________________________________\n");
            } else {
                texto.push_str(&format!("- {l}\n"));
            }
        }
    }
    texto.push_str(
        "\nAs notas das plataformas são uma estimativa: a nota oficial é a do Diário de Classe.\n\
         Documento com dado pessoal do estudante (LGPD): compartilhe só com quem precisa (estudante, responsáveis, \
         coordenação).\n",
    );
    Ok(RelatorioAluno {
        titulo,
        situacao: situacao.into(),
        motivo,
        entregues,
        cobraveis,
        por_fazer: p.vermelhos,
        reenviar: p.amarelos,
        secoes,
        texto,
        parecidos: Vec::new(),
    })
}

/// Nome e turma comparados sem acento, sem caixa e por palavras: "thyago dias" acha "Thyago Silva Dias".
pub fn normalizar(t: &str) -> String {
    t.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'º' | 'ª' | '°' => ' ',
            c if c.is_alphanumeric() => c.to_ascii_lowercase(),
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Todas as palavras da busca aparecem no nome (na ordem que for).
pub fn nome_bate(busca: &str, nome: &str) -> bool {
    let n: Vec<String> = normalizar(nome).split(' ').map(str::to_owned).collect();
    let b = normalizar(busca);
    !b.is_empty() && b.split(' ').all(|p| n.iter().any(|x| x == p))
}

/// Turma "2º C", "2ª C", "2 C", "2ª SÉRIE C" e "2C" são a mesma: série + letra.
pub fn turma_chave(t: &str) -> Option<(char, char)> {
    let n = normalizar(t).replace("serie", " ").replace("ano", " ");
    let toks: Vec<&str> = n.split_whitespace().collect();
    let mut serie = None;
    let mut letra = None;
    for (k, tok) in toks.iter().enumerate() {
        // "2o C" / "2a C": o "o"/"a" colado ao número é o ordinal digitado com letra comum, e a turma vem depois
        let mut c2 = tok.chars();
        if let (Some(d), Some('o' | 'a'), None) = (c2.next(), c2.next(), c2.next()) {
            let depois = toks.get(k + 1).filter(|w| w.len() == 1 && w.chars().all(|c| c.is_ascii_alphabetic()));
            if d.is_ascii_digit() && serie.is_none() && depois.is_some() {
                serie = Some(d);
                continue;
            }
        }
        let mut cs = tok.chars();
        match (cs.next(), cs.next(), cs.next()) {
            (Some(d), None, None) if d.is_ascii_digit() && serie.is_none() => serie = Some(d),
            (Some(d), Some(l), None) if d.is_ascii_digit() && l.is_ascii_alphabetic() && serie.is_none() => {
                serie = Some(d);
                letra = Some(l);
            }
            (Some(l), None, None) if l.is_ascii_alphabetic() && serie.is_some() && letra.is_none() => letra = Some(l),
            _ => {}
        }
    }
    Some((serie?, letra?))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::portal_aluno::{FaltasMateria, ItemAluno, SituacaoEntrega};

    /// Estudante FICTÍCIO, escrito do zero (regra 8: nada de dado real em teste).
    fn item(materia: &str, codigo: &str, tipo: TipoItem, situacao: SituacaoEntrega, nota: Option<f64>) -> ItemAluno {
        ItemAluno {
            materia: materia.into(),
            codigo: codigo.into(),
            titulo: format!("Atividade ({codigo})"),
            tipo,
            situacao,
            nota,
            nota_maxima: 10.0,
            avaliacao: String::new(),
            primeira_tentativa_certa: None,
            tentativas: None,
            link: "https://exemplo.invalid/atividade".into(),
        }
    }

    fn entrada(itens: Vec<ItemAluno>, faltas: Vec<FaltasMateria>) -> EntradaRelatorio {
        EntradaRelatorio {
            nome_completo: "Estudante Fictício da Silva".into(),
            turma: "2ª C".into(),
            escola: "Escola Exemplo".into(),
            gerado_em: "01/03/2030 10:00".into(),
            painel: EntradaPainel { primeiro_nome: "Estudante".into(), turma: "2ª C".into(), atualizado_em: "01/03/2030 09:50".into(), itens, faltas },
            fontes: vec![
                FonteRelatorio { nome: "Plataforma EP".into(), lida: true, detalhe: "lida em 01/03/2030 09:50".into() },
                FonteRelatorio { nome: "Tarefa SP".into(), lida: false, detalhe: "sessão da Sala do Futuro caiu".into() },
            ],
        }
    }

    #[test]
    fn relata_o_que_fez_o_que_falta_e_nao_inventa_frequencia() {
        use SituacaoEntrega::*;
        use TipoItem::*;
        let mut a = item("Banco de Dados", "S01A1", RegistroAula, Entregue, Some(8.0));
        a.avaliacao = "Bom trabalho, faltou a chave estrangeira.".into();
        let r = montar_relatorio(&entrada(
            vec![
                a,
                item("Banco de Dados", "S01A2", RegistroAula, NaoEntregue, None),
                item("Banco de Dados", "S01A2b", PauseResponda, Entregue, Some(10.0)),
                item("Redes", "S02A1", RegistroAula, ReabertoParaReenvio, Some(1.0)),
                item("Redes", "S09A1", RegistroAula, NaoLiberada, None),
                item("Tarefa SP", "", TarefaSp, Entregue, None),
            ],
            vec![],
        ))
        .unwrap();
        assert_eq!((r.entregues, r.cobraveis, r.por_fazer, r.reenviar), (3, 4, 1, 1), "não liberada não conta");
        assert_eq!(r.situacao, "Atenção");
        assert!(r.texto.contains("Estudante: Estudante Fictício da Silva") && r.texto.contains("Turma: 2ª C"));
        assert!(r.texto.contains("Tarefa SP: NÃO LIDA (sessão da Sala do Futuro caiu)"), "fonte que falhou aparece");
        assert!(r.texto.contains("Não lida pelo Ordoc"), "frequência sem dado não é inventada");
        assert!(r.texto.contains("Banco de Dados: fazer Atividade (S01A2)") && r.texto.contains("Redes: reenviar"));
        assert!(r.texto.contains("faltou a chave estrangeira") && r.texto.contains("(8,0 de 10,0)"));
        assert!(r.texto.contains("Pause e Responda feitos: 1 de 1"));
        assert!(!r.texto.contains("S09A1") || r.texto.contains("[não liberada]"));
    }

    #[test]
    fn critico_so_com_faltas_altas_e_nenhuma_entrega() {
        use SituacaoEntrega::*;
        let falta = |f| vec![FaltasMateria { materia: "Redes".into(), aulas_dadas: 40, faltas: f }];
        let nada = vec![item("Redes", "S01A1", TipoItem::RegistroAula, NaoEntregue, None)];
        assert_eq!(montar_relatorio(&entrada(nada.clone(), falta(10))).unwrap().situacao, "Crítico");
        let r = montar_relatorio(&entrada(nada, falta(2))).unwrap();
        assert_eq!(r.situacao, "Atenção");
        assert!(r.motivo.contains("nenhuma entrega"));
        let tudo = vec![item("Redes", "S01A1", TipoItem::RegistroAula, Entregue, Some(9.0))];
        let r = montar_relatorio(&entrada(tudo, falta(2))).unwrap();
        assert_eq!(r.situacao, "Em dia");
        assert!(!r.texto.contains("Não lida pelo Ordoc"), "com faltas lidas, a frequência entra por disciplina");
    }

    #[test]
    fn nome_e_turma_batem_sem_acento_nem_formato() {
        assert!(nome_bate("joao pedro", "João Pedro Souza"));
        assert!(nome_bate("SOUZA joão", "João Pedro Souza"));
        assert!(!nome_bate("joao paulo", "João Pedro Souza"));
        assert!(!nome_bate("", "João"));
        assert!(!nome_bate("jo", "João"), "palavra inteira, não pedaço");
        for t in ["2º C", "2ª C", "2 C", "2ª SÉRIE C", "2C", "2ª Série C - Técnico", "2o C", "2a C", "2a serie C"] {
            assert_eq!(turma_chave(t), Some(('2', 'c')), "{t}");
        }
        assert_eq!(turma_chave("Turma"), None);
        assert_eq!(turma_chave("2A"), Some(('2', 'a')), "turma A colada continua A");
        assert_ne!(turma_chave("3ª C"), turma_chave("2ª C"));
    }

    #[test]
    fn sugere_parecidos_sem_confundir_com_qualquer_um() {
        // nomes INVENTADOS
        let turma: Vec<String> =
            ["Thiago Fictício Souza", "Ana Dias Lima", "Tiago Exemplo", "Beatriz Moura", "Mateus Phellipe Rocha"].iter().map(|s| s.to_string()).collect();
        let p = parecidos("Thyago Dias", &turma);
        assert!(p.contains(&"Thiago Fictício Souza".to_string()) && p.contains(&"Tiago Exemplo".to_string()), "{p:?}");
        assert!(p.contains(&"Ana Dias Lima".to_string()), "sobrenome igual também aparece");
        assert!(!p.contains(&"Beatriz Moura".to_string()));
        assert!(parecidos("Matheus Felipe", &turma).contains(&"Mateus Phellipe Rocha".to_string()));
        assert!(parecidos("Zé", &turma).is_empty(), "palavra curta não sugere");
        assert!(!nome_bate("thyago dias", "Thiago Fictício Souza"), "sugestão não é match: o professor escolhe");
    }
}
