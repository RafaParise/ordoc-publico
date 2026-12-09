//! Concursos que o professor acompanha ("Vou me inscrever"): estado da inscrição, prazos (inscrição, boleto,
//! prova), os próximos marcos com a contagem de dias e o arquivo de agenda (.ics) com lembretes 3 dias e 1 dia
//! antes.
//!
//! Tudo fica SÓ no aparelho (`concursos.json` na pasta de dados). Nada de CPF, número de inscrição ou senha: a
//! inscrição e o pagamento são sempre do professor, no site oficial.

use serde::{Deserialize, Serialize};

/// Até quantos concursos a lista guarda (evita arquivo gigante por engano).
pub const LIMITE: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EstadoInscricao {
    #[default]
    Interessado,
    Inscrito,
    Pago,
    Isento,
    ProvaFeita,
    Desistiu,
    /// Trabalho em prova (fiscal, aplicador): chamado para trabalhar (25/11/2026).
    Convocado,
}

impl EstadoInscricao {
    pub const TODOS: [EstadoInscricao; 6] = [
        EstadoInscricao::Interessado,
        EstadoInscricao::Inscrito,
        EstadoInscricao::Pago,
        EstadoInscricao::Isento,
        EstadoInscricao::ProvaFeita,
        EstadoInscricao::Desistiu,
    ];

    pub fn rotulo(self) -> &'static str {
        match self {
            EstadoInscricao::Interessado => "Interessado",
            EstadoInscricao::Inscrito => "Inscrito",
            EstadoInscricao::Pago => "Pago",
            EstadoInscricao::Isento => "Isento",
            EstadoInscricao::ProvaFeita => "Prova feita",
            EstadoInscricao::Desistiu => "Desistiu",
            EstadoInscricao::Convocado => "Convocado",
        }
    }

    /// Os estados que fazem sentido para o tipo de oportunidade (fiscal não paga boleto nem é isento).
    pub fn do_tipo(tipo: &str) -> &'static [EstadoInscricao] {
        if tipo == "trabalho_em_prova" {
            &[
                EstadoInscricao::Interessado,
                EstadoInscricao::Inscrito,
                EstadoInscricao::Convocado,
                EstadoInscricao::ProvaFeita,
                EstadoInscricao::Desistiu,
            ]
        } else {
            &Self::TODOS
        }
    }

    /// Rótulo no tipo de oportunidade ("Cadastrado" e "Trabalhei" para fiscal/aplicador).
    pub fn rotulo_no(self, tipo: &str) -> &'static str {
        match (tipo, self) {
            ("trabalho_em_prova", EstadoInscricao::Inscrito) => "Cadastrado",
            ("trabalho_em_prova", EstadoInscricao::ProvaFeita) => "Trabalhei",
            (_, e) => e.rotulo(),
        }
    }

    /// Ainda vai fazer a prova (inscrição garantida).
    fn vai_fazer_prova(self) -> bool {
        matches!(self, EstadoInscricao::Inscrito | EstadoInscricao::Pago | EstadoInscricao::Isento | EstadoInscricao::Convocado)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ConcursoAcompanhado {
    /// Identificador estável (o link do edital, ou um texto curto para concurso digitado à mão).
    pub id: String,
    pub titulo: String,
    #[serde(default)]
    pub orgao: String,
    /// Cargo ou código escolhido (ex.: "Professor III Inglês, cód. 308").
    #[serde(default)]
    pub cargo: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub estado: EstadoInscricao,
    /// AAAA-MM-DD: último dia de inscrição.
    #[serde(default)]
    pub inscricao_ate: Option<String>,
    /// AAAA-MM-DD: vencimento do boleto da taxa.
    #[serde(default)]
    pub pagamento_ate: Option<String>,
    /// AAAA-MM-DD: dia da prova.
    #[serde(default)]
    pub prova_em: Option<String>,
    #[serde(default)]
    pub taxa: String,
    /// "" ou "concurso" (padrão), "processo_seletivo", "trabalho_em_prova", "curso", "outro" (25/11/2026).
    #[serde(default)]
    pub tipo: String,
    /// Outros prazos lidos do formulário/edital (convocação, avisar se não puder, pagamento), conferidos pelo professor.
    #[serde(default)]
    pub prazos: Vec<PrazoExtra>,
    /// O que é, quanto paga e as regras, em frases curtas (para lembrar sem abrir o link).
    #[serde(default)]
    pub resumo: Vec<String>,
    /// AAAA-MM-DD em que o cadastro foi enviado (o Ordoc anota ao ver a página "resposta registrada").
    #[serde(default)]
    pub inscrito_em: Option<String>,
    /// Texto integral da descrição (regra 4: nada se perde), até 6000 letras.
    #[serde(default)]
    pub descricao: String,
}

/// Prazo a mais de uma oportunidade (além de inscrição, boleto e prova).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PrazoExtra {
    /// "inscricao", "convocacao", "avisar", "evento", "pagamento" ou "outro".
    pub tipo: String,
    /// Frase para a tela ("Convocação prevista").
    pub o_que: String,
    /// AAAA-MM-DD.
    pub data: String,
}

/// Um prazo que vem pela frente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marco {
    pub concurso_id: String,
    pub titulo: String,
    /// "prova", "inscricao" ou "pagamento".
    pub tipo: String,
    /// Frase para a tela ("Prova", "Último dia de inscrição", "Vence o boleto").
    pub o_que: String,
    /// AAAA-MM-DD.
    pub data: String,
    /// Dias de hoje até a data (0 = hoje).
    pub dias: i64,
    /// Faltam 3 dias ou menos: aviso na frente.
    pub urgente: bool,
}

/// O que a tela recebe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct VisaoConcursos {
    pub itens: Vec<ConcursoAcompanhado>,
    pub marcos: Vec<Marco>,
}

/// Dia civil (contagem de dias desde uma origem fixa) de "AAAA-MM-DD"; `None` se a data não existe.
fn dia_civil(s: &str) -> Option<i64> {
    if s.len() != 10 || s.as_bytes().get(4) != Some(&b'-') || s.as_bytes().get(7) != Some(&b'-') {
        return None;
    }
    let a: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    let bissexto = (a % 4 == 0 && a % 100 != 0) || a % 400 == 0;
    let dias_no_mes = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if bissexto => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=dias_no_mes).contains(&d) || !(1900..=2200).contains(&a) {
        return None;
    }
    let (a2, m2) = if m <= 2 { (a - 1, m + 9) } else { (a, m - 3) };
    let era = a2.div_euclid(400);
    let yoe = a2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe)
}

/// Dias de `de` até `ate` (datas AAAA-MM-DD).
pub fn dias_entre(de: &str, ate: &str) -> Option<i64> {
    Some(dia_civil(ate)? - dia_civil(de)?)
}

/// Confere um concurso antes de gravar. Devolve a frase do problema para a tela.
pub fn validar(c: &ConcursoAcompanhado) -> Result<(), String> {
    if c.id.trim().is_empty() || c.id.len() > 500 {
        return Err("concurso sem identificação".into());
    }
    if c.titulo.trim().is_empty() || c.titulo.chars().count() > 200 {
        return Err("o nome do concurso precisa ter de 1 a 200 letras".into());
    }
    if c.cargo.chars().count() > 120 || c.orgao.chars().count() > 200 || c.taxa.chars().count() > 60 {
        return Err("texto longo demais (cargo até 120, órgão até 200, taxa até 60 letras)".into());
    }
    if !c.link.is_empty() && !c.link.starts_with("https://") && !c.link.starts_with("http://") {
        return Err("o link precisa começar por https://".into());
    }
    if c.prazos.len() > 12 || c.resumo.len() > 12 || c.descricao.chars().count() > 6000 {
        return Err("resumo longo demais (até 12 prazos, 12 frases e 6000 letras de descrição)".into());
    }
    if c.resumo.iter().any(|r| r.chars().count() > 300) || c.tipo.len() > 40 {
        return Err("frase do resumo longa demais (até 300 letras)".into());
    }
    for p in &c.prazos {
        if p.o_que.trim().is_empty() || p.o_que.chars().count() > 80 || p.tipo.len() > 20 || dia_civil(&p.data).is_none() {
            return Err(format!("prazo inválido: {}", p.o_que.chars().take(40).collect::<String>()));
        }
    }
    if c.inscrito_em.as_deref().is_some_and(|d| dia_civil(d).is_none()) {
        return Err("data do cadastro inválida".into());
    }
    for (nome, data) in [("inscrição", &c.inscricao_ate), ("boleto", &c.pagamento_ate), ("prova", &c.prova_em)] {
        if let Some(d) = data.as_deref().filter(|d| !d.is_empty()) {
            if dia_civil(d).is_none() {
                return Err(format!("data da {nome} inválida (use o calendário)"));
            }
        }
    }
    Ok(())
}

/// Grava (ou troca) um concurso na lista, pelo `id`. Datas vazias viram `None`.
pub fn salvar(lista: &mut Vec<ConcursoAcompanhado>, mut c: ConcursoAcompanhado) -> Result<(), String> {
    for d in [&mut c.inscricao_ate, &mut c.pagamento_ate, &mut c.prova_em] {
        if d.as_deref().is_some_and(|x| x.trim().is_empty()) {
            *d = None;
        }
    }
    c.titulo = c.titulo.trim().to_owned();
    c.cargo = c.cargo.trim().to_owned();
    validar(&c)?;
    if let Some(existente) = lista.iter_mut().find(|x| x.id == c.id) {
        *existente = c;
    } else {
        if lista.len() >= LIMITE {
            return Err(format!("a lista já tem {LIMITE} concursos: remova os antigos"));
        }
        lista.push(c);
    }
    Ok(())
}

/// Os próximos prazos (de hoje em diante), do mais perto para o mais longe.
/// - Interessado: o último dia de inscrição (e a prova, para saber se compensa);
/// - Inscrito: o boleto (se ainda não pagou) e a prova;
/// - Pago / Isento: a prova;
/// - Prova feita / Desistiu: nada.
pub fn marcos(lista: &[ConcursoAcompanhado], hoje: &str) -> Vec<Marco> {
    let mut saida = Vec::new();
    for c in lista {
        let mut por = |tipo: &str, o_que: &str, data: &Option<String>| {
            if let Some(d) = data.as_deref() {
                if let Some(dias) = dias_entre(hoje, d).filter(|n| *n >= 0) {
                    saida.push(Marco {
                        concurso_id: c.id.clone(),
                        titulo: c.titulo.clone(),
                        tipo: tipo.to_owned(),
                        o_que: o_que.to_owned(),
                        data: d.to_owned(),
                        dias,
                        urgente: dias <= 3,
                    });
                }
            }
        };
        let trabalho = c.tipo == "trabalho_em_prova";
        // prazos lidos do formulário/edital: antes do cadastro só o fim do cadastro e o dia; depois, os outros
        for p in &c.prazos {
            let antes = matches!(p.tipo.as_str(), "inscricao" | "evento");
            let vale = match c.estado {
                EstadoInscricao::Interessado => antes,
                EstadoInscricao::ProvaFeita => p.tipo == "pagamento",
                EstadoInscricao::Desistiu => false,
                _ => p.tipo != "inscricao",
            };
            let repetido = (p.tipo == "inscricao" && c.inscricao_ate.as_deref() == Some(p.data.as_str()))
                || (p.tipo == "evento" && c.prova_em.as_deref() == Some(p.data.as_str()));
            if vale && !repetido {
                let o_que = if c.estado == EstadoInscricao::Interessado && p.tipo == "evento" {
                    format!("{} (ainda sem cadastro)", p.o_que)
                } else {
                    p.o_que.clone()
                };
                por(&p.tipo, &o_que, &Some(p.data.clone()));
            }
        }
        let dia = if trabalho { "Dia de trabalhar" } else { "Prova" };
        match c.estado {
            EstadoInscricao::Interessado => {
                por("inscricao", if trabalho { "Último dia do cadastro" } else { "Último dia de inscrição" }, &c.inscricao_ate);
                por("prova", if trabalho { "Dia de trabalhar (ainda sem cadastro)" } else { "Prova (ainda sem inscrição)" }, &c.prova_em);
            }
            EstadoInscricao::Inscrito => {
                por("pagamento", "Vence o boleto da taxa", &c.pagamento_ate);
                por("prova", dia, &c.prova_em);
            }
            e if e.vai_fazer_prova() => por("prova", dia, &c.prova_em),
            _ => {}
        }
    }
    saida.sort_by(|a, b| (a.dias, &a.titulo).cmp(&(b.dias, &b.titulo)));
    saida
}

pub fn visao(lista: Vec<ConcursoAcompanhado>, hoje: &str) -> VisaoConcursos {
    let marcos = marcos(&lista, hoje);
    VisaoConcursos { itens: lista, marcos }
}

/// Carimbo do .ics (AAAAMMDDTHHMMSSZ) a partir dos segundos desde 1970 (UTC).
pub fn carimbo_utc(segundos: i64) -> String {
    let dias = segundos.div_euclid(86_400);
    let resto = segundos.rem_euclid(86_400);
    // dias desde 1970-01-01 -> data civil (algoritmo de Howard Hinnant)
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = yoe + era * 400 + i64::from(m <= 2);
    format!("{a:04}{m:02}{d:02}T{:02}{:02}{:02}Z", resto / 3600, resto % 3600 / 60, resto % 60)
}

/// Texto seguro para o .ics (RFC 5545: barra, vírgula, ponto e vírgula e quebra de linha escapados).
fn ics_texto(s: &str) -> String {
    let mut t = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => t.push_str("\\\\"),
            ';' => t.push_str("\\;"),
            ',' => t.push_str("\\,"),
            '\n' => t.push_str("\\n"),
            '\r' => {}
            c if c.is_control() => {}
            c => t.push(c),
        }
    }
    t
}

/// Linha do .ics dobrada em 75 bytes (sem cortar letra acentuada no meio).
fn ics_linha(saida: &mut String, linha: &str) {
    let mut atual = 0usize;
    for (i, c) in linha.char_indices() {
        let limite = if i == 0 || atual == 0 { 75 } else { 74 };
        if i - atual + c.len_utf8() > limite && i > atual {
            saida.push_str(&linha[atual..i]);
            saida.push_str("\r\n ");
            atual = i;
        }
    }
    saida.push_str(&linha[atual..]);
    saida.push_str("\r\n");
}

/// Agenda (.ics) com um evento de dia inteiro por prazo, e lembretes 3 dias e 1 dia antes. `carimbo` =
/// AAAAMMDDTHHMMSSZ (quando o arquivo foi feito).
pub fn agenda_ics(lista: &[ConcursoAcompanhado], hoje: &str, carimbo: &str) -> String {
    let mut s = String::new();
    for l in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Ordoc//Concursos//PT-BR", "CALSCALE:GREGORIAN"] {
        ics_linha(&mut s, l);
    }
    for m in marcos(lista, hoje) {
        let Some(dia) = dia_civil(&m.data) else { continue };
        let inicio = m.data.replace('-', "");
        // o dia seguinte, para o evento de dia inteiro (DTEND é exclusivo)
        let fim = (1..=3)
            .map(|k| {
                let a: i64 = m.data[0..4].parse().unwrap_or(0);
                // procura a data civil seguinte varrendo mês/ano (datas válidas, sem relógio)
                let candidato = |ano: i64, mes: i64, d: i64| format!("{ano:04}-{mes:02}-{d:02}");
                let mes: i64 = m.data[5..7].parse().unwrap_or(1);
                let d: i64 = m.data[8..10].parse().unwrap_or(1);
                match k {
                    1 => candidato(a, mes, d + 1),
                    2 => candidato(if mes == 12 { a + 1 } else { a }, if mes == 12 { 1 } else { mes + 1 }, 1),
                    _ => candidato(a + 1, 1, 1),
                }
            })
            .find(|c| dia_civil(c) == Some(dia + 1))
            .unwrap_or_else(|| m.data.clone())
            .replace('-', "");
        let mut uid: u64 = 0xcbf2_9ce4_8422_2325;
        for b in format!("{}|{}", m.concurso_id, m.tipo).bytes() {
            uid = (uid ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        let resumo = format!("{}: {}", m.o_que, m.titulo);
        ics_linha(&mut s, "BEGIN:VEVENT");
        ics_linha(&mut s, &format!("UID:{uid:016x}@ordoc"));
        ics_linha(&mut s, &format!("DTSTAMP:{carimbo}"));
        ics_linha(&mut s, &format!("DTSTART;VALUE=DATE:{inicio}"));
        ics_linha(&mut s, &format!("DTEND;VALUE=DATE:{fim}"));
        ics_linha(&mut s, &format!("SUMMARY:{}", ics_texto(&resumo)));
        ics_linha(&mut s, "DESCRIPTION:Lembrete do Ordoc. Confira a data no edital oficial.");
        for antes in ["-P3D", "-P1D"] {
            ics_linha(&mut s, "BEGIN:VALARM");
            ics_linha(&mut s, "ACTION:DISPLAY");
            ics_linha(&mut s, &format!("DESCRIPTION:{}", ics_texto(&resumo)));
            ics_linha(&mut s, &format!("TRIGGER:{antes}"));
            ics_linha(&mut s, "END:VALARM");
        }
        ics_linha(&mut s, "END:VEVENT");
    }
    ics_linha(&mut s, "END:VCALENDAR");
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> ConcursoAcompanhado {
        ConcursoAcompanhado {
            id: "https://exemplo.invalid/edital-1".into(),
            titulo: "Concurso Exemplo, Prefeitura Fictícia".into(),
            orgao: "Prefeitura Fictícia".into(),
            cargo: "Professor, cód. 999".into(),
            link: "https://exemplo.invalid/edital-1".into(),
            estado: EstadoInscricao::Interessado,
            inscricao_ate: Some("2026-12-10".into()),
            pagamento_ate: Some("2026-12-11".into()),
            prova_em: Some("2027-01-24".into()),
            taxa: "R$ 96,00".into(),
            ..Default::default()
        }
    }

    /// Fiscal de vestibulinho FICTÍCIO: prazos lidos do formulário.
    fn fiscal() -> ConcursoAcompanhado {
        let p = |tipo: &str, o_que: &str, data: &str| PrazoExtra { tipo: tipo.into(), o_que: o_que.into(), data: data.into() };
        ConcursoAcompanhado {
            id: "https://docs.google.com/forms/d/e/InventadoTeste123/viewform".into(),
            titulo: "Fiscal no Vestibulinho da Escola Inventada".into(),
            tipo: "trabalho_em_prova".into(),
            prova_em: Some("2026-12-06".into()),
            prazos: vec![
                p("convocacao", "Convocação prevista", "2026-11-30"),
                p("avisar", "Avisar se não puder ir, até", "2026-12-02"),
                p("evento", "Dia do trabalho/prova", "2026-12-06"),
                p("pagamento", "Pagamento previsto até", "2027-01-05"),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn trabalho_em_prova_tem_estados_e_prazos_proprios() {
        let mut c = fiscal();
        assert!(!EstadoInscricao::do_tipo("trabalho_em_prova").contains(&EstadoInscricao::Pago));
        assert_eq!(EstadoInscricao::Inscrito.rotulo_no("trabalho_em_prova"), "Cadastrado");
        assert_eq!(EstadoInscricao::Inscrito.rotulo_no("concurso"), "Inscrito");
        // antes do cadastro: só o dia (o evento repetido com prova_em não aparece duas vezes)
        let m = marcos(&[c.clone()], "2026-11-25");
        assert_eq!(m.iter().map(|x| x.o_que.as_str()).collect::<Vec<_>>(), ["Dia de trabalhar (ainda sem cadastro)"]);
        c.estado = EstadoInscricao::Inscrito;
        let m = marcos(&[c.clone()], "2026-11-25");
        assert_eq!(
            m.iter().map(|x| x.o_que.as_str()).collect::<Vec<_>>(),
            ["Convocação prevista", "Avisar se não puder ir, até", "Dia de trabalhar", "Pagamento previsto até"]
        );
        c.estado = EstadoInscricao::ProvaFeita;
        let m = marcos(&[c.clone()], "2026-12-07");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].o_que, "Pagamento previsto até");
        let mut l = Vec::new();
        salvar(&mut l, c.clone()).unwrap();
        c.prazos[0].data = "2026-13-01".into();
        assert!(salvar(&mut l, c).is_err());
    }

    #[test]
    fn dias_contam_virada_de_ano_e_bissexto() {
        assert_eq!(dias_entre("2026-11-19", "2026-12-10"), Some(21));
        assert_eq!(dias_entre("2026-11-19", "2027-01-24"), Some(66));
        assert_eq!(dias_entre("2028-02-28", "2028-03-01"), Some(2));
        assert_eq!(dias_entre("2026-02-30", "2026-03-01"), None);
        assert_eq!(dias_entre("19/11/2026", "2026-12-10"), None);
    }

    #[test]
    fn marcos_seguem_o_estado() {
        let mut c = exemplo();
        let m = marcos(&[c.clone()], "2026-11-19");
        assert_eq!(m.iter().map(|x| x.tipo.as_str()).collect::<Vec<_>>(), ["inscricao", "prova"]);
        assert_eq!(m[0].dias, 21);
        c.estado = EstadoInscricao::Inscrito;
        let m = marcos(&[c.clone()], "2026-12-08");
        assert_eq!(m[0].tipo, "pagamento");
        assert!(m[0].urgente, "3 dias antes do boleto já é aviso na frente");
        c.estado = EstadoInscricao::Isento;
        assert_eq!(marcos(&[c.clone()], "2026-11-19").len(), 1);
        c.estado = EstadoInscricao::ProvaFeita;
        assert!(marcos(&[c.clone()], "2026-11-19").is_empty());
        // prazo vencido não aparece
        c.estado = EstadoInscricao::Interessado;
        let m = marcos(&[c], "2026-12-20");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].tipo, "prova");
    }

    #[test]
    fn salvar_valida_troca_e_limita() {
        let mut l = Vec::new();
        salvar(&mut l, exemplo()).unwrap();
        let mut c = exemplo();
        c.estado = EstadoInscricao::Pago;
        c.prova_em = Some(String::new());
        salvar(&mut l, c).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].estado, EstadoInscricao::Pago);
        assert_eq!(l[0].prova_em, None, "data vazia vira sem data");
        let mut ruim = exemplo();
        ruim.id = "outro".into();
        ruim.prova_em = Some("2027-02-31".into());
        assert!(salvar(&mut l, ruim).is_err());
        let mut ruim = exemplo();
        ruim.id = "outro".into();
        ruim.link = "javascript:alert(1)".into();
        assert!(salvar(&mut l, ruim).is_err());
        for i in 0..LIMITE {
            let mut c = exemplo();
            c.id = format!("c{i}");
            let _ = salvar(&mut l, c);
        }
        assert_eq!(l.len(), LIMITE);
    }

    #[test]
    fn agenda_tem_eventos_lembretes_e_escapes() {
        let mut c = exemplo();
        c.estado = EstadoInscricao::Inscrito;
        c.titulo = "Concurso; teste, com vírgula\nnova linha".into();
        let ics = agenda_ics(&[c], "2026-11-19", "20261119T100000Z");
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
        assert_eq!(ics.matches("BEGIN:VEVENT").count(), 2, "boleto e prova");
        assert_eq!(ics.matches("TRIGGER:-P3D").count(), 2);
        assert_eq!(ics.matches("TRIGGER:-P1D").count(), 2);
        assert!(ics.contains("DTSTART;VALUE=DATE:20270124\r\nDTEND;VALUE=DATE:20270125"));
        assert!(ics.contains("DTSTART;VALUE=DATE:20261211\r\nDTEND;VALUE=DATE:20261212"));
        assert!(ics.contains("teste\\, com vírgula\\nnova linha"));
        assert!(!ics.contains("teste; "), "ponto e vírgula escapado");
        assert!(ics.lines().all(|l| l.len() <= 75), "linhas dobradas em 75 bytes");
    }

    #[test]
    fn carimbo_em_utc() {
        assert_eq!(carimbo_utc(0), "19700101T000000Z");
        // 19/11/2026 10:00:00 UTC
        assert_eq!(carimbo_utc(1_795_082_400), "20261119T100000Z");
    }

    #[test]
    fn virada_de_mes_e_ano_no_fim_do_evento() {
        let mut c = exemplo();
        c.estado = EstadoInscricao::Pago;
        c.prova_em = Some("2026-12-31".into());
        let ics = agenda_ics(&[c.clone()], "2026-11-19", "20261119T100000Z");
        assert!(ics.contains("DTEND;VALUE=DATE:20270101"));
        c.prova_em = Some("2026-11-30".into());
        let ics = agenda_ics(&[c], "2026-11-19", "20261119T100000Z");
        assert!(ics.contains("DTEND;VALUE=DATE:20261201"));
    }
}
