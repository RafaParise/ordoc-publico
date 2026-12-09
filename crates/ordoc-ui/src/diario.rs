//! Tela "Diário": o professor escolhe o dia (setas ou calendário do celular) e toca na turma; as aulas do dia vêm do
//! Professor Presente com a cor, e cada aula sem chamada ou registro já vem com a ação pronta: copiar a chamada de
//! uma aula verde da mesma turma e lançar o registro montado do escopo oficial (semana e aula ajustáveis por toque).
//! Nada de digitar: escolas, turmas e disciplinas são botões. Ocorrências com frases prontas e a hora do aparelho.
//! A tela só mostra e pergunta; quem lê e grava no portal é o back (`src-tauri/src/diario.rs`), com o "sim".
//! O estado mora no app (`EstadoDiario`): ler, conferir e lançar correm em segundo plano (faixa de tarefas), o
//! professor pode ir a outra tela e volta com tudo como deixou. O perfil (Professor / Professor Eventual) é
//! perguntado uma vez e usado sozinho depois do login.

use std::collections::HashMap;

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::escopo;
use ordoc_core::registro_aula::{montar_texto, Ocorrencia};
use ordoc_core::visao::AulaDiaVisao;
use serde::{Deserialize, Serialize};

use crate::ponte::chamar;
use crate::tarefas::Tarefas;
use crate::Tela;

#[derive(Debug, Clone, Default, Deserialize)]
struct DiaDoDiario {
    data: String,
    aulas: Vec<AulaDiaVisao>,
    #[serde(default)]
    turmas: Vec<(String, String)>,
    #[serde(default)]
    aviso: String,
    /// "turma curta|HH:MM" das aulas cujo registro o Ordoc já lançou e conferiu.
    #[serde(default)]
    registros_feitos: Vec<String>,
    /// Material Digital já visto no Diário ("turma curta|disciplina").
    #[serde(default)]
    materiais: HashMap<String, MaterialT>,
    /// Hora (HH:MM) em que a tela recebeu a leitura da SED.
    #[serde(skip)]
    lido_em: String,
}

/// Como a aula está NA SED, para o professor não precisar abrir a SED (pedido de 28/11/2026): classe de cor, ícone,
/// cor por extenso e o que falta, juntando a cor da SED com o que o Ordoc sabe (chamada lida como salva, registro já
/// lançado por ele). Estado sempre com cor + ícone + texto (acessibilidade).
fn situacao_sed(d: &DiaDoDiario, a: &AulaDiaVisao, chamada_salva: bool) -> (&'static str, &'static str, &'static str, String) {
    match a.cor.as_str() {
        "verde" => ("sed-verde", "🟢", "SED verde", "LANÇADA: chamada e registro no Diário".into()),
        "amarelo" => ("sed-amarelo", "🟡", "SED amarela", "falta a chamada ou o registro desta aula".into()),
        "vermelho" => ("sed-vermelho", "🔴", "SED vermelha", "falta registrada no dia (ex.: aula dada por eventual)".into()),
        "branco" => (
            "sed-branco",
            "⚪",
            "SED branca",
            if registro_lancado(d, a) {
                "registro já lançado; falta a CHAMADA (não está salva no Diário)".into()
            } else if chamada_salva {
                "chamada salva; falta o REGISTRO".into()
            } else {
                "sem lançamento: falta a chamada e o registro".into()
            },
        ),
        "grade" => ("sed-cinza", "⚫", "Ainda sem aula na SED", "veio da grade da semana anterior".into()),
        _ => ("sed-cinza", "❔", "SED sem informação", String::new()),
    }
}

/// O ensaio mostrou só o que o professor já viu nos requisitos? Pulado "porque já está assim" não é surpresa; registro
/// que seria substituído, ou item pulado por outro motivo (chamada salva diferente, origem sem chamada), é.
fn sem_surpresa(p: &Preparo) -> bool {
    let benigno = |x: &str| x.contains("já está assim") || x.contains("igual à de origem") || x.contains("já tem registro") || x.contains("fica a desta aula");
    !p.chave.is_empty() && !p.itens.is_empty() && p.itens.iter().all(|i| !i.ficaria.contains("SUBSTITUI")) && p.pulados.iter().all(|x| benigno(x))
}

/// Resumo do dia na SED: "3 🟢 verdes · 1 ⚪ branca".
fn resumo_sed(aulas: &[AulaDiaVisao]) -> String {
    let n = |c: &str| aulas.iter().filter(|a| a.cor == c).count();
    let mut p = Vec::new();
    for (cor, ic, um, varios) in [("verde", "🟢", "verde", "verdes"), ("branco", "⚪", "branca", "brancas"), ("amarelo", "🟡", "amarela", "amarelas"), ("vermelho", "🔴", "vermelha", "vermelhas"), ("grade", "⚫", "sem aula na SED", "sem aula na SED")] {
        let k = n(cor);
        if k > 0 {
            p.push(format!("{k} {ic} {}", if k == 1 { um } else { varios }));
        }
    }
    p.join(" · ")
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct MaterialT {
    #[serde(default)]
    data: String,
    #[serde(default)]
    secao: bool,
    #[serde(default)]
    opcoes: Vec<OpcaoMaterialT>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct OpcaoMaterialT {
    #[serde(default)]
    txt: String,
    #[serde(default)]
    tarefa: bool,
}

/// "2026-11-24" -> "24/11".
fn data_curta(d: &str) -> String {
    match (d.get(8..10), d.get(5..7)) {
        (Some(dia), Some(mes)) => format!("{dia}/{mes}"),
        _ => d.to_owned(),
    }
}

/// O registro desta aula já foi lançado e conferido pelo Ordoc.
fn registro_lancado(d: &DiaDoDiario, a: &AulaDiaVisao) -> bool {
    d.registros_feitos.contains(&format!("{}|{}", escopo::turma_curta(&a.turma), a.inicio))
}

/// O Material Digital que o Ordoc já viu no Diário para a disciplina desta turma. Enquanto nenhuma disciplina mostrou
/// "Tarefa Disponível", o sinal não é confiável (o rótulo pode ser outro) e nada é desmarcado: vale o comportamento
/// antigo (marcada; o ensaio confere).
fn material_visto<'a>(d: &'a DiaDoDiario, a: &AulaDiaVisao) -> Option<&'a MaterialT> {
    let sinal = d.materiais.values().any(|m| m.opcoes.iter().any(|o| o.tarefa));
    sinal.then(|| d.materiais.get(&format!("{}|{}", escopo::turma_curta(&a.turma), a.disciplina))).flatten()
}

/// As opções do material que têm "Tarefa Disponível" (só elas mandam Tarefa SP ao aluno).
fn opcoes_com_tarefa(m: &MaterialT) -> Vec<String> {
    m.opcoes.iter().filter(|o| o.tarefa).map(|o| o.txt.clone()).collect()
}

/// Aula branca com o registro já lançado = a chamada dela não está salva; uma aula VERDE da turma no dia tem a chamada
/// salva de verdade e serve de origem segura (28/11/2026: "sempre sobra uma aula no final").
fn origem_segura<'a>(d: &'a DiaDoDiario, a: &AulaDiaVisao) -> Option<&'a AulaDiaVisao> {
    (a.cor == "branco" && registro_lancado(d, a))
        .then(|| origens_possiveis(&d.aulas, a).into_iter().find(|o| o.cor == "verde"))
        .flatten()
}

#[derive(Debug, Clone, Default, Deserialize)]
struct OcorrenciaT {
    #[serde(default)]
    turma: String,
    hora: String,
    tipo: String,
    descricao: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Item {
    rotulo: String,
    ficaria: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Preparo {
    chave: String,
    itens: Vec<Item>,
    pergunta: String,
    #[serde(default)]
    pulados: Vec<String>,
    /// Turmas e dias sem chamada nenhuma no Diário (o ensaio leu agora).
    #[serde(default)]
    sem_chamada: Vec<SemChamadaT>,
    /// Aulas com chamada JÁ SALVA no Diário (a SED deixa branca só com a chamada).
    #[serde(default)]
    com_chamada: Vec<ComChamadaT>,
}

#[derive(Debug, Clone, Deserialize)]
struct ComChamadaT {
    data: String,
    turma: String,
    horario: String,
}

/// Moldura + letras do campo de um requisito (pedido do Rafael, 28/11/2026): vermelho enquanto falta, verde quando
/// cumprido. None = a aula não tem esse requisito (sem cor).
fn classe_req(base: &str, ok: Option<bool>) -> String {
    match ok {
        Some(true) => format!("{base} req-ok"),
        Some(false) => format!("{base} req-falta"),
        None => base.to_owned(),
    }
}

/// Chave de uma aula NUM DIA (a mesma aula se repete toda semana: a marcação de um dia não vale para outro).
fn chave_dia(data: &str, a: &AulaDiaVisao) -> String {
    format!("{data}|{}", chave(a))
}

/// Chave de uma aula com chamada feita: dia, turma curta e horário.
fn chave_feita(data: &str, turma: &str, horario: &str) -> String {
    format!("{data}|{}|{}", escopo::turma_curta(turma), horario.chars().take(5).collect::<String>())
}

#[derive(Debug, Clone, Deserialize)]
struct SemChamadaT {
    data: String,
    escola: String,
    turma: String,
}

/// Uma turma num dia sem chamada: as aulas dela no dia (da primeira para a última). A chamada feita uma vez vale para
/// todas (pedido do Rafael, 28/11/2026: "o Pôr em dia já deve ir pedindo para fazer a chamada").
#[derive(Debug, Clone)]
struct GrupoChamada {
    data: String,
    aulas: Vec<AulaDiaVisao>,
}

/// Os grupos que precisam da chamada do professor: os que o ensaio leu sem chamada nenhuma e as aulas sozinhas da
/// turma no dia (sem outra para copiar) que ainda não estão verdes. Só dentro do prazo e de aula que já começou.
fn grupos_para_chamada(dias: &[DiaDoDiario], sem: &[SemChamadaT], hoje: &str, agora: &str) -> Vec<GrupoChamada> {
    let mut grupos: Vec<GrupoChamada> = Vec::new();
    for d in dias {
        if !no_prazo(&d.data, hoje) {
            continue;
        }
        let mut turmas: Vec<(String, String)> = d.aulas.iter().map(|a| (a.escola.clone(), escopo::turma_curta(&a.turma))).collect();
        turmas.sort();
        turmas.dedup();
        for (escola, turma) in turmas {
            let mut aulas: Vec<AulaDiaVisao> = d
                .aulas
                .iter()
                .filter(|a| a.escola == escola && escopo::turma_curta(&a.turma) == turma && a.cor != "grade" && ja_comecou(a, &d.data, hoje, agora))
                .cloned()
                .collect();
            aulas.sort_by(|a, b| a.inicio.cmp(&b.inicio));
            if aulas.is_empty() || aulas.iter().any(|a| a.cor == "verde") {
                continue;
            }
            let lido_sem = sem.iter().any(|s| s.data == d.data && s.escola == escola && escopo::turma_curta(&s.turma) == turma);
            let sozinha = aulas.len() == 1 && (aulas[0].cor == "branco" || aulas[0].cor == "amarelo");
            if lido_sem || sozinha {
                grupos.push(GrupoChamada { data: d.data.clone(), aulas });
            }
        }
    }
    grupos.sort_by(|a, b| (a.data.as_str(), a.aulas[0].inicio.as_str()).cmp(&(b.data.as_str(), b.aulas[0].inicio.as_str())));
    grupos
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Alvo {
    escola: String,
    /// vazio: o back usa o perfil guardado
    perfil: String,
    turma: String,
    disciplina: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Ponta {
    alvo: Alvo,
    horario: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum Operacao {
    /// Repetir a chamada já salva de qualquer outra aula da turma no dia (o back acha qual).
    CopiarDaTurma { data: String, destino: Ponta, candidatas: Vec<Ponta>, por_cima: bool },
    Registro { data: String, aula: Ponta, texto: String, material: String, forcar: bool },
    /// Chamada pelo aviso da escola: os nomes são as faltas (casados na página do Diário, no aparelho).
    FaltasPorNome { data: String, aula: Ponta, nomes: Vec<String> },
    /// Chamada feita na tela do Ordoc (cartões C/F): só NÚMEROS vão ao back; o nome fica na tela.
    Chamada { data: String, aula: Ponta, presencas: Vec<String>, faltas: Vec<String> },
}

/// Um aluno na lista da turma (vem do Diário, só para esta tela; nunca vai a disco, log ou IA).
#[derive(Debug, Clone, Default, Deserialize)]
struct AlunoT {
    numero: String,
    #[serde(default)]
    nome: String,
    #[serde(default)]
    dispensado: bool,
    #[serde(default)]
    marca: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct ListaT {
    alunos: Vec<AlunoT>,
    #[serde(default)]
    ultima_alteracao: String,
    #[serde(default)]
    sem_lancamento: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct FreqT {
    #[serde(default)]
    alunos: u32,
    #[serde(default)]
    presencas: u32,
    #[serde(default)]
    tem_chamada: bool,
    #[serde(default)]
    ultima_alteracao: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct RegT {
    #[serde(default)]
    ja_tem_registro: bool,
    #[serde(default)]
    texto: String,
    #[serde(default)]
    ultima_alteracao: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct SituacaoT {
    frequencia: Option<FreqT>,
    registro: Option<RegT>,
    #[serde(default)]
    avisos: Vec<String>,
}

/// O que o professor escolheu para UMA aula.
#[derive(Debug, Clone, Default, PartialEq)]
struct Plano {
    /// Chave da aula da mesma turma de onde copiar a chamada (vazio = não copiar).
    copiar_de: String,
    /// Correção: copiar mesmo se esta aula já tem chamada (o ensaio mostra antes; grava só com o "sim").
    por_cima: bool,
    registro: bool,
    semana: u32,
    aula: u32,
    tarefa: bool,
    /// Opção do Material Digital escolhida (rótulo); vazio = a do escopo da semana.
    material_escolhido: String,
    incluir_ocorrencias: bool,
}

fn chave(a: &AulaDiaVisao) -> String {
    format!("{}|{}|{}|{}", a.escola, a.turma, a.disciplina, a.inicio)
}

/// Chave da turma no dia (o aviso da escola vale para todas as aulas dela).
fn chave_turma(a: &AulaDiaVisao) -> String {
    format!("{}|{}", a.escola, a.turma)
}

/// Lê os nomes de um aviso colado pelo professor (ex.: "revisar a chamada... 2A / NOME SOBRENOME / ..."): uma linha
/// por nome, em MAIÚSCULAS, com nome e sobrenome e sem números. Cabeçalhos ("2A", "Professores revisar...", "o que
/// faltaram") ficam de fora. Fica só na memória do aparelho.
/// Nome sem acento, em maiúsculas e com um espaço só (para casar a lista da AOE com a lista da turma).
pub(crate) fn norm_nome(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => 'A',
            'é' | 'ê' | 'É' | 'Ê' => 'E',
            'í' | 'Í' => 'I',
            'ó' | 'ô' | 'õ' | 'Ó' | 'Ô' | 'Õ' => 'O',
            'ú' | 'ü' | 'Ú' | 'Ü' => 'U',
            'ç' | 'Ç' => 'C',
            x => x.to_ascii_uppercase(),
        })
        .collect::<String>()
        .split(|c: char| !c.is_ascii_alphabetic() && c != '\'')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A lista colada (mensagem da AOE no WhatsApp): nomes, um por linha, com ou sem número na frente ("3 - Fulana"),
/// ou só os números de chamada ("3, 7, 12"). Linhas de cabeçalho ("Faltaram na 2ª A", datas) ficam de fora.
fn ler_lista_colada(texto: &str) -> (Vec<String>, Vec<String>) {
    const CABECALHO: [&str; 13] = ["CHAMADA", "FALTARAM", "FALTAS", "FALTOU", "PRESENTES", "PROFESSOR", "PROFESSORES", "LISTA", "TURMA", "SERIE", "ALUNOS", "SEGUINTES", "DIA"];
    let (mut nomes, mut numeros) = (Vec::new(), Vec::new());
    for linha in texto.lines().take(120) {
        let tem_letra = linha.chars().any(char::is_alphabetic);
        if !tem_letra {
            for n in linha.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()) {
                if let Ok(v) = n.parse::<u32>() {
                    if (1..=99).contains(&v) && !numeros.contains(&v.to_string()) {
                        numeros.push(v.to_string());
                    }
                }
            }
            continue;
        }
        // tira o número da frente ("3 - ", "03.", "•") e o que vier depois de um traço longo (observação)
        let sem_num = linha.trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace() || "-–.:)•*º°".contains(c));
        let n = norm_nome(sem_num);
        let palavras: Vec<&str> = n.split(' ').collect();
        if palavras.len() < 2 || palavras.len() > 7 || sem_num.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        if palavras.iter().any(|w| CABECALHO.contains(w)) || nomes.contains(&n) {
            continue;
        }
        nomes.push(n);
    }
    (nomes, numeros)
}

/// Casa a lista colada com a turma (`(número, nome)` dos ativos): nome igual, ou todas as palavras do nome colado
/// dentro de UM só nome da turma ("MARIA SILVA" = "MARIA APARECIDA DA SILVA"); dois candidatos = não casa. Devolve os
/// números achados e o que não achou (só para mostrar na tela).
pub(crate) fn casar_lista(turma: &[(String, String)], nomes: &[String], numeros: &[String]) -> (Vec<String>, Vec<String>) {
    let mut achados: Vec<String> = Vec::new();
    let mut nao: Vec<String> = Vec::new();
    for n in numeros {
        if turma.iter().any(|(num, _)| num.trim_start_matches('0') == n.as_str()) {
            let num = turma.iter().find(|(num, _)| num.trim_start_matches('0') == n.as_str()).map(|(x, _)| x.clone()).unwrap_or_default();
            if !achados.contains(&num) {
                achados.push(num);
            }
        } else {
            nao.push(format!("nº {n}"));
        }
    }
    for nome in nomes {
        let ws: Vec<&str> = nome.split(' ').collect();
        let iguais: Vec<&(String, String)> = turma.iter().filter(|(_, t)| norm_nome(t) == *nome).collect();
        let candidatos: Vec<&(String, String)> = if iguais.len() == 1 {
            iguais
        } else {
            turma.iter().filter(|(_, t)| { let tn = norm_nome(t); let tw: Vec<&str> = tn.split(' ').collect(); ws.iter().all(|w| tw.contains(w)) }).collect()
        };
        match candidatos.as_slice() {
            [(num, _)] => {
                if !achados.contains(num) {
                    achados.push(num.clone());
                }
            }
            _ => nao.push(nome.clone()),
        }
    }
    (achados, nao)
}

fn nomes_do_aviso(texto: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for linha in texto.lines() {
        let l = linha.split_whitespace().collect::<Vec<_>>().join(" ");
        let palavras = l.split(' ').filter(|w| !w.is_empty()).count();
        let so_letras = l.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '\'' || c == '-');
        let maiusculas = l.chars().any(char::is_alphabetic) && l == l.to_uppercase();
        if palavras >= 2 && so_letras && maiusculas && l.chars().count() <= 80 && !v.contains(&l) {
            v.push(l);
        }
    }
    v.truncate(60);
    v
}

fn ponta(a: &AulaDiaVisao) -> Ponta {
    Ponta { alvo: Alvo { escola: a.escola.clone(), perfil: String::new(), turma: a.turma.clone(), disciplina: a.disciplina.clone() }, horario: a.inicio.clone() }
}

fn disc_curta(d: &str) -> String {
    match escopo::componente_da_disciplina(d) {
        Some("logica") => "Lógica".into(),
        Some("ccm") => "Carreira".into(),
        Some("redes") => "Redes".into(),
        Some("ageis") => "Ágeis".into(),
        Some("back") => "Back-End".into(),
        Some("front") => "Front-End".into(),
        Some("bd") => "Banco de Dados".into(),
        _ => d.chars().take(28).collect(),
    }
}

/// HH:MM do aparelho.
fn agora_local() -> String {
    let d = js_sys::Date::new_0();
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

/// A aula já começou (ou é de dia passado): só dela se repete chamada, e só para ela (pedido de 20/11/2026).
fn ja_comecou(a: &AulaDiaVisao, data: &str, hoje: &str, agora: &str) -> bool {
    data < hoje || (data == hoje && a.inicio.get(..5).unwrap_or(&a.inicio) <= agora)
}

fn hoje_local() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

fn mudar_dia(data: &str, dias: i64) -> String {
    ordoc_core::somar_dias(data, dias).unwrap_or_else(|_| data.to_owned())
}

/// O back pulou a leitura das aulas do dia porque o professor pediu outro dia depois (texto de
/// `comandos::LEITURA_SUBSTITUIDA`, no src-tauri).
fn leitura_substituida(erro: &str) -> bool {
    erro.contains("leitura trocada por outra mais nova")
}

thread_local! {
    /// Número da última leitura das aulas do dia pedida pela TELA (29/11/2026): só ela solta o "carregando". Fora dos
    /// sinais da tela de propósito: a leitura pode terminar com a tela já fechada.
    static LEITURA_DA_TELA: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// 29/11/2026: o fim do "Sim" contava toda linha como "conferida" (também ERRO, PULADO e "NÃO foram lançados") e
/// terminava verde. Só as linhas "OK:" são gravações conferidas; o resto de `total` não ficou gravado. Devolve
/// (ok, mensagem): ok só com todos os itens gravados.
fn resumo_do_sim(linhas: &[String], total: usize) -> (bool, String) {
    let gravados = linhas.iter().filter(|l| l.starts_with("OK:")).count();
    let falhas = total.saturating_sub(gravados);
    if falhas == 0 && gravados > 0 {
        (true, format!("{gravados} de {total} gravados e conferidos no Diário"))
    } else if total == 0 {
        (false, "nada foi gravado".to_owned())
    } else {
        (false, format!("{gravados} de {total} gravados; {falhas} com erro, pulados ou não lançados (veja a lista)"))
    }
}

fn data_extenso(data: &str) -> String {
    const DIAS: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
    let sem = ordoc_core::dia_da_semana(data).ok().and_then(|d| DIAS.get(usize::from(d))).copied().unwrap_or("");
    match (data.get(8..10), data.get(5..7)) {
        (Some(d), Some(m)) => format!("{sem}, {d}/{m}"),
        _ => data.to_owned(),
    }
}

/// O professor ainda pode lançar? (5 dias corridos contando o dia da aula; nada no futuro.)
fn no_prazo(data: &str, hoje: &str) -> bool {
    data <= hoje && data >= mudar_dia(hoje, -4).as_str()
}

fn cor_classe(cor: &str) -> &'static str {
    match cor {
        "verde" => "cor verde",
        "amarelo" => "cor amarelo",
        "vermelho" => "cor vermelho",
        "branco" => "cor branco",
        _ => "cor cinza",
    }
}

fn cor_texto(cor: &str) -> &'static str {
    match cor {
        "verde" => "chamada e registro lançados",
        "amarelo" => "falta chamada ou registro",
        "branco" => "nada lançado",
        "vermelho" => "lançada por eventual",
        "grade" => "pela grade (ainda sem aula no dia)",
        _ => "sem informação",
    }
}

/// De onde a chamada pode ser copiada: as outras aulas da MESMA turma no dia, de qualquer disciplina (pedido de
/// 19/11/2026: "replicar a mesma chamada para outras matérias da mesma turma"). Verde primeiro; depois pela hora. O
/// Professor Presente atrasa (aula com chamada no Diário ainda branca), então a cor não decide: o ensaio lê a origem
/// no Diário e pula a cópia se ela ainda não tem chamada.
/// O registro "lido" vale para a aula do escopo que o professor leu; ligar/desligar Tarefa e ocorrências não pede
/// reler (28/11/2026: o botão ficava apagado sem motivo visível).
fn assinatura_registro(p: &Plano) -> String {
    format!("{}|{}", p.semana, p.aula)
}

fn origens_possiveis<'a>(aulas: &'a [AulaDiaVisao], a: &AulaDiaVisao) -> Vec<&'a AulaDiaVisao> {
    let mut v: Vec<&AulaDiaVisao> = aulas
        .iter()
        .filter(|o| o.escola == a.escola && o.turma == a.turma && o.inicio != a.inicio && o.cor != "grade")
        .collect();
    v.sort_by_key(|o| (o.cor != "verde", o.inicio.clone()));
    v
}

/// Plano inicial: copiar da aula verde da turma ou, sem verde, da PRIMEIRA aula da turma no dia (a primeira não copia
/// de ninguém: é onde o professor costuma fazer a chamada); registro do escopo (semana do calendário, aula = ordem
/// da disciplina no dia), com a Tarefa SP marcada.
fn planos_iniciais(dia: &DiaDoDiario, hoje: &str) -> HashMap<String, Plano> {
    let mut m = HashMap::new();
    let lancavel = no_prazo(&dia.data, hoje);
    let (bim, sem) = escopo::semana_estimada(&dia.data);
    for a in &dia.aulas {
        if a.cor == "verde" || !lancavel || a.cor == "grade" || a.cor == "vermelho" {
            continue;
        }
        // 20/11/2026: o professor faz a chamada em QUALQUER aula da turma; o back procura em todas qual está salva
        let origem = origens_possiveis(&dia.aulas, a).into_iter().next().map(chave).unwrap_or_default();
        let ordem = dia
            .aulas
            .iter()
            .filter(|o| o.escola == a.escola && o.turma == a.turma && o.disciplina == a.disciplina && o.inicio <= a.inicio)
            .count();
        let comp = escopo::componente_da_disciplina(&a.disciplina);
        // cada componente numera as semanas do bimestre do seu jeito (CCM S19-S24, Lógica S21-S26)
        let sem = comp.map(|c| escopo::semana_estimada_de(c, &dia.data).1).unwrap_or(sem);
        let n_aulas = comp.map(|c| escopo::aulas_na_semana(c, bim, sem)).unwrap_or(0).max(1);
        // 28/11/2026 (Rafael: "só Redes tem tarefa neste bimestre"): a Tarefa SP vem marcada só onde o Diário já mostrou
        // material com "Tarefa Disponível"; disciplina ainda não vista fica marcada e o ensaio confere
        let (tarefa, material_escolhido) = match material_visto(dia, a) {
            Some(mv) => {
                let com = opcoes_com_tarefa(mv);
                let prefixo = comp.and_then(|c| escopo::prefixo_material(c, bim, sem)).unwrap_or_default();
                let escolhido = com.iter().find(|t| !prefixo.is_empty() && t.contains(&prefixo)).or_else(|| com.first()).cloned().unwrap_or_default();
                (mv.secao && !com.is_empty(), escolhido)
            }
            None => (true, String::new()),
        };
        let (copiar_de, por_cima) = match origem_segura(dia, a) {
            Some(o) => (chave(o), true),
            None => (origem, false),
        };
        m.insert(
            chave(a),
            Plano {
                copiar_de,
                por_cima,
                registro: comp.is_some(),
                semana: sem,
                aula: u32::try_from(ordem).unwrap_or(1).clamp(1, n_aulas),
                tarefa,
                material_escolhido,
                incluir_ocorrencias: false,
            },
        );
    }
    m
}

fn texto_registro(a: &AulaDiaVisao, p: &Plano, data: &str, ocorrencias: &[OcorrenciaT]) -> Result<String, String> {
    let comp = escopo::componente_da_disciplina(&a.disciplina).ok_or("disciplina fora do escopo do técnico")?;
    let (bim, _) = escopo::semana_estimada(data);
    let mut r = escopo::rascunho_ou_continuidade(comp, bim, p.semana, p.aula, p.tarefa).ok_or("aula não existe no escopo (ajuste semana ou aula)")?;
    let da_turma: Vec<Ocorrencia> = ocorrencias
        .iter()
        .filter(|o| escopo::turma_curta(&o.turma) == escopo::turma_curta(&a.turma))
        .map(|o| Ocorrencia { hora: o.hora.clone(), tipo: o.tipo.clone(), descricao: o.descricao.clone() })
        .collect();
    r.ocorrencias = da_turma;
    r.incluir_ocorrencias = p.incluir_ocorrencias;
    montar_texto(&r).map_err(|e| e.to_string())
}

const TIPOS: [&str; 4] = ["comportamento", "saída antecipada", "infraestrutura", "outro"];
const FRASES: [&str; 6] = [
    "conversa excessiva durante a explicação",
    "uso de celular fora da atividade",
    "saiu da sala sem autorização",
    "desrespeito ao professor ou colegas",
    "internet / computadores sem funcionar",
    "chegou atrasado",
];

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
struct Preferencias {
    #[serde(default)]
    perfil_diario: String,
}

/// Estado da tela Diário guardado no app: sobrevive à troca de tela e recebe o fim das tarefas em segundo plano.
#[derive(Clone, Copy)]
pub struct EstadoDiario {
    data: RwSignal<String>,
    dia: RwSignal<Option<DiaDoDiario>>,
    carregando: RwSignal<bool>,
    filtro_escola: RwSignal<String>,
    filtro_turma: RwSignal<String>,
    planos: RwSignal<HashMap<String, Plano>>,
    textos: RwSignal<HashMap<String, String>>,
    aberta: RwSignal<String>,
    ocorrencias: RwSignal<Vec<OcorrenciaT>>,
    /// Aviso da escola por turma (nomes de quem faltou), só na memória: nunca em disco, log ou IA.
    avisos: RwSignal<HashMap<String, Vec<String>>>,
    preparo: RwSignal<Option<Preparo>>,
    /// Os dias lidos no último Pôr em dia e as turmas que esperam a chamada do professor.
    dias_lidos: RwSignal<Vec<DiaDoDiario>>,
    chamadas_faltam: RwSignal<Vec<GrupoChamada>>,
    /// Aulas que o Diário mostrou com chamada salva (chave_feita), juntadas a cada ensaio da sessão.
    feitas: RwSignal<std::collections::HashSet<String>>,
    /// De onde veio a prévia aberta: "aula:<chave>", "dia:<data>", "grupo:<data|turma>" ou "lote" (Pôr em dia). A
    /// prévia e o "Sim" aparecem JUNTO do botão que a pediu (28/11/2026: a janela de cima ficava escondida).
    escopo_preparo: RwSignal<String>,
    /// Chamada marcada pelo professor e guardada (ainda não gravada), por aula NO DIA (`chave_dia`): entra no "Enviar".
    chamadas_prontas: RwSignal<HashMap<String, Vec<Operacao>>>,
    /// Texto de registro que o professor abriu e leu, por aula no dia (`chave_dia`). Vale só se o texto que vai ser
    /// enviado for o MESMO que ele leu (mudou o plano ou o texto = ler de novo).
    registro_visto: RwSignal<HashMap<String, String>>,
    /// Turmas num dia ("data|turma curta") em que o Diário mostrou que ninguém fez a chamada: "Repetir" não serve.
    turmas_sem_chamada: RwSignal<std::collections::HashSet<String>>,
    /// Um "Sim" gravando agora (o "✖ Parar" some: a gravação não para no meio).
    gravando: RwSignal<bool>,
    /// Os dias do lote em gravação (para a conferência na SED depois do Sim).
    datas_lote: RwSignal<Vec<String>>,
    /// "✖ Parar" pedido no Pôr em dia (vale antes do próximo dia).
    parar_pedido: RwSignal<bool>,
    resultado: RwSignal<Vec<String>>,
    situacao: RwSignal<String>,
    ocupado: RwSignal<bool>,
    /// None = ainda lendo; Some("") = perguntar.
    perfil: RwSignal<Option<String>>,
}

impl EstadoDiario {
    pub fn novo() -> Self {
        // 28/11/2026: a chamada feita no Ordoc e ainda não enviada sobrevive a fechar/reinstalar o app (cifrada no
        // aparelho pelo back); só as que ainda estão no prazo voltam
        let chamadas_prontas: RwSignal<HashMap<String, Vec<Operacao>>> = RwSignal::new(HashMap::new());
        let carregou = RwSignal::new(false);
        leptos::task::spawn_local(async move {
            if let Ok(m) = chamar::<HashMap<String, Vec<Operacao>>>("chamadas_guardadas_ler", ()).await {
                let hoje = hoje_local();
                chamadas_prontas.update(|c| {
                    for (k, v) in m {
                        if k.get(..10).is_some_and(|d| no_prazo(d, &hoje)) {
                            c.entry(k).or_insert(v);
                        }
                    }
                });
            }
            carregou.set(true);
        });
        Effect::new(move |_| {
            #[derive(Serialize)]
            struct Args {
                itens: HashMap<String, Vec<Operacao>>,
            }
            let itens = chamadas_prontas.get();
            if !carregou.get() {
                return;
            }
            leptos::task::spawn_local(async move {
                let _ = chamar::<()>("chamadas_guardadas_salvar", Args { itens }).await;
            });
        });
        EstadoDiario {
            data: RwSignal::new(hoje_local()),
            dia: RwSignal::new(None),
            carregando: RwSignal::new(false),
            filtro_escola: RwSignal::new(String::new()),
            filtro_turma: RwSignal::new(String::new()),
            planos: RwSignal::new(HashMap::new()),
            textos: RwSignal::new(HashMap::new()),
            aberta: RwSignal::new(String::new()),
            ocorrencias: RwSignal::new(Vec::new()),
            avisos: RwSignal::new(HashMap::new()),
            preparo: RwSignal::new(None),
            dias_lidos: RwSignal::new(Vec::new()),
            chamadas_faltam: RwSignal::new(Vec::new()),
            feitas: RwSignal::new(std::collections::HashSet::new()),
            escopo_preparo: RwSignal::new(String::new()),
            chamadas_prontas,
            registro_visto: RwSignal::new(HashMap::new()),
            turmas_sem_chamada: RwSignal::new(std::collections::HashSet::new()),
            gravando: RwSignal::new(false),
            datas_lote: RwSignal::new(Vec::new()),
            parar_pedido: RwSignal::new(false),
            resultado: RwSignal::new(Vec::new()),
            situacao: RwSignal::new(String::new()),
            ocupado: RwSignal::new(false),
            perfil: RwSignal::new(None),
        }
    }
}

#[component]
pub fn TelaDiario() -> impl IntoView {
    let EstadoDiario {
        data,
        dia,
        carregando,
        filtro_escola,
        filtro_turma,
        planos,
        textos,
        aberta,
        ocorrencias,
        avisos,
        preparo,
        dias_lidos,
        chamadas_faltam,
        feitas,
        escopo_preparo,
        chamadas_prontas,
        registro_visto,
        turmas_sem_chamada,
        gravando,
        datas_lote,
        parar_pedido,
        resultado,
        situacao,
        ocupado,
        perfil,
    } = expect_context::<EstadoDiario>();
    let tarefas = expect_context::<Tarefas>();
    let hoje_s = StoredValue::new(hoje_local());

    if perfil.get_untracked().is_none() {
        spawn_local(async move {
            let p = chamar::<Preferencias>("preferencias", ()).await.unwrap_or_default();
            perfil.set(Some(p.perfil_diario));
        });
    }
    let escolher_perfil = move |novo: &'static str| {
        perfil.set(Some(novo.to_owned()));
        spawn_local(async move {
            #[derive(Serialize)]
            struct Args {
                preferencias: Preferencias,
            }
            if let Err(e) = chamar::<()>("preferencias_salvar", Args { preferencias: Preferencias { perfil_diario: novo.into() } }).await {
                situacao.set(e);
            }
        });
    };

    let carregar_ocorrencias = move || {
        #[derive(Serialize)]
        struct Args {
            turma: String,
            data: String,
        }
        let d = data.get_untracked();
        spawn_local(async move {
            if let Ok(v) = chamar::<Vec<OcorrenciaT>>("ocorrencias_do_dia", Args { turma: String::new(), data: d }).await {
                ocorrencias.set(v);
            }
        });
    };

    // 28/11/2026: a prévia automática do dia de hoje (19/11) saiu: rodava escondida por até 12 min e travava os botões
    // sem aviso. Agora cada aula tem seus requisitos e o botão "Enviar" dela; o dia todo tem o dele no fim.
    let carregar = move || {
        #[derive(Serialize)]
        struct Args {
            data: String,
            tarefa: String,
            /// 29/11/2026: só esta leitura (a da tela) pode ser trocada pelo back por outra mais nova
            substituivel: bool,
        }
        // outra leitura pode estar correndo (o professor trocou de dia no meio): esta entra na fila do back e só a
        // do dia que está na tela é aplicada
        let d = data.get_untracked();
        let minha = LEITURA_DA_TELA.with(|c| {
            c.set(c.get() + 1);
            c.get()
        });
        carregando.set(true);
        preparo.set(None);
        // o aviso da escola vale para UM dia: ler outro dia (ou reler) não pode levar os nomes de ontem para hoje
        avisos.set(HashMap::new());
        resultado.set(Vec::new());
        situacao.set(String::new());
        tarefas.descartar_correndo("Aulas do dia");
        let id = tarefas.iniciar("Aulas do dia", &format!("Lendo {} na SED", data_extenso(&d)), Tela::Diario);
        // lido AGORA: a leitura pode terminar com a tela já fechada, e o StoredValue dela morre junto (19/11: derrubava
        // a interface inteira ao sair do Diário durante a leitura)
        let hoje = hoje_s.get_value();
        spawn_local(async move {
            match chamar::<DiaDoDiario>("diario_aulas_do_dia", Args { data: d.clone(), tarefa: id.clone(), substituivel: true }).await {
                Ok(mut v) => {
                    v.lido_em = agora_local();
                    let pend = v.aulas.iter().filter(|a| a.cor != "verde" && a.cor != "grade").count();
                    let msg = format!("{}: {} aula(s), {} com algo a lançar", data_extenso(&d), v.aulas.len(), pend);
                    // o professor pode ter trocado de dia enquanto lia: só aplica se ainda é o mesmo
                    if data.get_untracked() == d {
                        planos.set(planos_iniciais(&v, &hoje));
                        textos.set(HashMap::new());
                        dia.set(Some(v));
                    }
                    tarefas.terminar(&id, true, msg);
                }
                // o back pulou esta leitura porque outra mais nova foi pedida: nada muda na tela (a nova responde).
                // 29/11/2026: a tarefa dela termina pelo id (antes o `return` a deixava "correndo" se não tinha sido
                // descartada da faixa, e o "carregando" ficava preso)
                Err(e) if leitura_substituida(&e) => tarefas.terminar(&id, false, "Leitura trocada por outra mais nova"),
                Err(e) => {
                    if data.get_untracked() == d {
                        dia.set(None);
                        situacao.set(e.clone());
                    }
                    tarefas.terminar(&id, false, e);
                }
            }
            // 29/11/2026: só a leitura MAIS NOVA da tela encerra o "carregando" (uma velha do mesmo dia, ao reler,
            // não pode soltar o "Lendo…" com a nova ainda na fila; e a mais nova sempre solta, mesmo se substituída)
            if LEITURA_DA_TELA.with(std::cell::Cell::get) == minha {
                carregando.set(false);
            }
        });
        carregar_ocorrencias();
    };
    if dia.get_untracked().is_none() && situacao.get_untracked().is_empty() {
        carregar();
    }

    let ir_para = move |nova: String| {
        if nova != data.get_untracked() {
            // 28/11/2026 (Rafael): durante a leitura a tela mostrava as aulas do dia ANTERIOR (todas verdes) com a data
            // nova, e o professor podia sair achando que estava tudo em dia. Agora a lista some até a SED responder.
            dia.set(None);
            data.set(nova);
            carregar();
        }
    };

    // aulas visíveis com os filtros
    let visiveis = move || -> Vec<AulaDiaVisao> {
        let (fe, ft) = (filtro_escola.get(), filtro_turma.get());
        let hoje_na_tela = data.get();
        dia.get()
            .filter(|d| d.data == hoje_na_tela)
            .map(|d| {
                d.aulas
                    .into_iter()
                    .filter(|a| fe.is_empty() || a.escola == fe)
                    .filter(|a| ft.is_empty() || escopo::turma_curta(&a.turma) == ft)
                    .collect()
            })
            .unwrap_or_default()
    };


    // O "Sim" grava só o que foi conferido: qualquer mudança no que vai ser lançado (marcas, textos, aviso, chamada
    // guardada) derruba a prévia.
    Effect::new(move |anterior: Option<()>| {
        planos.track();
        textos.track();
        avisos.track();
        chamadas_prontas.track();
        if anterior.is_some() && preparo.with_untracked(|p| p.as_ref().is_some_and(|p| !p.chave.is_empty())) {
            preparo.set(None);
            situacao.set("Você mudou o que vai ser lançado: toque em Enviar de novo para conferir.".into());
        }
    });

    Effect::new(move |_| {
        preparo.with(|p| {
            if let Some(p) = p {
                if !p.com_chamada.is_empty() {
                    feitas.update(|f| f.extend(p.com_chamada.iter().map(|c| chave_feita(&c.data, &c.turma, &c.horario))));
                }
                if !p.sem_chamada.is_empty() {
                    turmas_sem_chamada.update(|t| t.extend(p.sem_chamada.iter().map(|g| format!("{}|{}", g.data, escopo::turma_curta(&g.turma)))));
                }
            }
        });
    });

    // Um lote (uma aula, o dia todo, uma turma): confere no Diário e a prévia com o "Sim" aparece junto do botão que
    // pediu (escopo).

    // Pôr em dia: lê os 5 dias do prazo na SED (do mais antigo, que vence primeiro; um por vez), ensaia TUDO o que dá
    // para lançar e deixa um "sim" só. O que precisa da chamada do professor aparece listado.
    let por_em_dia_agora = move || {
        #[derive(Serialize)]
        struct ArgsDia {
            data: String,
            tarefa: String,
        }
        #[derive(Serialize)]
        struct ArgsPrep {
            operacoes: Vec<Operacao>,
            tarefa: String,
        }
        if ocupado.get_untracked() {
            return;
        }
        let hoje = hoje_s.get_value();
        ocupado.set(true);
        parar_pedido.set(false);
        preparo.set(None);
        escopo_preparo.set("lote".into());
        resultado.set(Vec::new());
        situacao.set("Pondo em dia os 5 dias do prazo: lendo cada dia na SED e conferindo no Diário, sem gravar nada. Pode usar o app enquanto isso. Se pedir login, entre e o Ordoc continua sozinho.".into());
        let id = tarefas.iniciar("Pôr em dia", "lendo os 5 dias do prazo na SED", Tela::Diario);
        spawn_local(async move {
            let (mut ops, mut falhas, mut resumo) = (Vec::new(), Vec::new(), Vec::new());
            let mut datas: Vec<String> = Vec::new();
            let mut lidos: Vec<DiaDoDiario> = Vec::new();
            chamadas_faltam.set(Vec::new());
            let mut precisa_entrar = false;
            for k in (0..=4).rev() {
                if parar_pedido.get_untracked() {
                    tarefas.terminar(&id, false, "parado por você");
                    situacao.set("Pôr em dia parado por você. Nada foi gravado.".into());
                    ocupado.set(false);
                    return;
                }
                let d = mudar_dia(&hoje, -k);
                match chamar::<DiaDoDiario>("diario_aulas_do_dia", ArgsDia { data: d.clone(), tarefa: id.clone() }).await {
                    Ok(v) if v.aviso.is_empty() => {
                        let pend = v.aulas.iter().filter(|a| a.cor != "verde" && a.cor != "grade").count();
                        if pend > 0 {
                            datas.push(d.clone());
                        }
                        // dia passado sem aula lida é suspeito (a SED pode não ter aberto o dia): aparece no resumo
                        resumo.push(format!("{}: {} aula(s), {} a acertar", data_extenso(&d), v.aulas.len(), pend));
                        ops.extend(ops_do_dia(&v, &hoje, &agora_local()));
                        lidos.push(v);
                    }
                    Ok(v) => {
                        let login = pede_login(&v.aviso);
                        falhas.push(format!("{}: {}", data_extenso(&d), v.aviso));
                        if login {
                            precisa_entrar = true;
                            break;
                        }
                    }
                    Err(e) => {
                        let login = pede_login(&e);
                        falhas.push(format!("{}: {e}", data_extenso(&d)));
                        if login {
                            precisa_entrar = true;
                            break;
                        }
                    }
                }
            }
            // sessão vencida: os outros dias dariam o mesmo erro (5 min cada); para já e diz o que fazer
            if precisa_entrar {
                let msg = "A SED pediu para entrar de novo. Faça o login na página que o Ordoc abriu (ou toque em \"Entrar em todos os sistemas\" na tela Hoje) e depois toque em Pôr em dia outra vez.".to_owned();
                tarefas.terminar(&id, false, "a SED pediu login");
                situacao.set(msg);
                ocupado.set(false);
                return;
            }
            let mut avisos_txt = vec![format!("Lido na SED: {}.", resumo.join("; "))];
            // turmas sem outra aula para copiar já aparecem agora; as que o ensaio ler sem chamada entram depois dele
            let sozinhas = grupos_para_chamada(&lidos, &[], &hoje, &agora_local());
            chamadas_faltam.set(sozinhas.clone());
            dias_lidos.set(lidos);
            if !falhas.is_empty() {
                avisos_txt.push(format!("Não deu para ler: {} (toque em Pôr em dia de novo).", falhas.join("; ")));
            }
            // o "sim" vale para no máximo 16 lançamentos (trava do back): vão os dos dias mais antigos, que vencem antes
            if ops.len() > MAX_LOTE {
                avisos_txt.push(format!(
                    "Mais {} lançamento(s) dos dias mais novos ficam para depois deste sim: toque em Pôr em dia de novo.",
                    ops.len() - MAX_LOTE
                ));
                ops.truncate(MAX_LOTE);
            }
            if ops.is_empty() {
                let msg = if sozinhas.is_empty() && falhas.is_empty() {
                    format!("Tudo verde nos 5 dias do prazo. {}", avisos_txt.join(" "))
                } else {
                    avisos_txt.join(" ")
                };
                tarefas.terminar(&id, falhas.is_empty(), "nada a lançar sozinho");
                situacao.set(msg);
                ocupado.set(false);
                return;
            }
            if parar_pedido.get_untracked() {
                tarefas.terminar(&id, false, "parado por você");
                situacao.set("Pôr em dia parado por você. Nada foi gravado.".into());
                ocupado.set(false);
                return;
            }
            match chamar::<Preparo>("diario_preparar", ArgsPrep { operacoes: ops, tarefa: id.clone() }).await {
                Ok(p) => {
                    let msg = match (p.itens.len(), p.pulados.len()) {
                        (0, _) => "nada a lançar: tudo já estava no Diário".to_owned(),
                        (n, 0) => format!("{n} item(ns) dos 5 dias prontos: falta o seu sim"),
                        (n, j) => format!("{n} item(ns) dos 5 dias prontos, {j} já estavam lançados: falta o seu sim"),
                    };
                    tarefas.terminar(&id, true, msg);
                    let grupos = dias_lidos.with_untracked(|d| grupos_para_chamada(d, &p.sem_chamada, &hoje, &agora_local()));
                    if !grupos.is_empty() {
                        avisos_txt.push(format!("{} turma(s) sem chamada nenhuma no dia: faça a chamada logo abaixo (vale para todas as aulas da turma no dia).", grupos.len()));
                    }
                    chamadas_faltam.set(grupos);
                    situacao.set(avisos_txt.join(" "));
                    datas_lote.set(datas);
                    preparo.set(Some(p));
                }
                Err(e) => {
                    situacao.set(e.clone());
                    tarefas.terminar(&id, false, e);
                }
            }
            ocupado.set(false);
        });
    };
    let por_em_dia = move |_: leptos::ev::MouseEvent| por_em_dia_agora();
    // fase 2 da IA em toda tela: a barra de cima pede a ação e a tela roda o MESMO botão (com a caixa do Sim)
    if let Some(crate::pilares::AcaoPedida(pedida)) = use_context::<crate::pilares::AcaoPedida>() {
        Effect::new(move |_| match pedida.get() {
            Some("diario.por_em_dia") => {
                pedida.set(None);
                por_em_dia_agora();
            }
            Some("diario.ler") => {
                pedida.set(None);
                carregar();
            }
            _ => {}
        });
    }

    let confirmar_agora = move || {
        #[derive(Serialize)]
        struct Args {
            chave: String,
            tarefa: String,
        }
        let Some(p) = preparo.get_untracked() else { return };
        ocupado.set(true);
        gravando.set(true);
        situacao.set("Lançando e conferindo cada item. Pode usar o app enquanto isso.".into());
        let id = tarefas.iniciar("Lançar no Diário", &format!("{} item(ns)", p.itens.len()), Tela::Diario);
        spawn_local(async move {
            match chamar::<Vec<String>>("diario_confirmar", Args { chave: p.chave, tarefa: id.clone() }).await {
                Ok(mut v) => {
                    let (tudo_gravado, msg) = resumo_do_sim(&v, p.itens.len());
                    tarefas.terminar(&id, tudo_gravado, msg);
                    // conferência na SED (Professor Presente atualiza na hora): cada dia lançado, quantas verdes
                    #[derive(Serialize)]
                    struct ArgsDia {
                        data: String,
                        tarefa: String,
                    }
                    for d in datas_lote.get_untracked() {
                        match chamar::<DiaDoDiario>("diario_aulas_do_dia", ArgsDia { data: d.clone(), tarefa: id.clone() }).await {
                            Ok(dia_sed) if dia_sed.aviso.is_empty() => {
                                let total = dia_sed.aulas.iter().filter(|a| a.cor != "grade").count();
                                let verdes = dia_sed.aulas.iter().filter(|a| a.cor == "verde").count();
                                let faltam: Vec<String> = dia_sed
                                    .aulas
                                    .iter()
                                    .filter(|a| a.cor != "verde" && a.cor != "grade")
                                    .map(|a| format!("{} {} {} ({})", a.inicio, escopo::turma_curta(&a.turma), disc_curta(&a.disciplina), cor_texto(&a.cor)))
                                    .collect();
                                v.push(if faltam.is_empty() {
                                    format!("SED agora, {}: TUDO VERDE ({verdes} de {total})", data_extenso(&d))
                                } else {
                                    format!("SED agora, {}: {verdes} de {total} verdes; falta: {}", data_extenso(&d), faltam.join("; "))
                                });
                                if dia_sed.aulas.iter().any(|a| a.cor == "branco") {
                                    v.push("Aula BRANCA com o registro já lançado = a chamada dela não está salva no Diário: abra a aula e toque em \"A aula continua branca na SED?\".".into());
                                }
                            }
                            Ok(dia_sed) => v.push(format!("SED agora, {}: não deu para conferir ({})", data_extenso(&d), dia_sed.aviso)),
                            Err(e) => v.push(format!("SED agora, {}: não deu para conferir ({e})", data_extenso(&d))),
                        }
                    }
                    datas_lote.set(Vec::new());
                    chamadas_prontas.set(HashMap::new());
                    registro_visto.set(HashMap::new());
                    carregar();
                    resultado.set(v);
                    situacao.set(String::new());
                }
                Err(e) => {
                    situacao.set(e.clone());
                    tarefas.terminar(&id, false, e);
                }
            }
            preparo.set(None);
            ocupado.set(false);
            gravando.set(false);
        });
    };
    let preparar_ops = move |ops: Vec<Operacao>, rotulo: String, escopo: String| {
        #[derive(Serialize)]
        struct Args {
            operacoes: Vec<Operacao>,
            tarefa: String,
        }
        if ops.is_empty() || ocupado.get_untracked() {
            return;
        }
        let auto = escopo.starts_with("auto:");
        let d = data.get_untracked();
        ocupado.set(true);
        preparo.set(None);
        escopo_preparo.set(escopo);
        resultado.set(Vec::new());
        situacao.set("Conferindo no Diário sem gravar nada (uns segundos por aula). O \"Sim\" aparece junto do botão que você tocou.".into());
        let id = tarefas.iniciar(&rotulo, "conferindo no Diário", Tela::Diario);
        spawn_local(async move {
            match chamar::<Preparo>("diario_preparar", Args { operacoes: ops, tarefa: id.clone() }).await {
                Ok(p) => {
                    // 28/11/2026 (Rafael: "o botão de enviar já deve ser o sim"): o toque no "✅ Sim, enviar" foi o sim do
                    // professor para o que os requisitos mostravam; o ensaio só confere. Se o Diário mostrou exatamente
                    // isso, grava na hora. Qualquer surpresa (algo pulado por outro motivo, registro substituído) para e
                    // mostra a prévia com o motivo, esperando um novo Sim.
                    let sem_surpresa = auto && sem_surpresa(&p);
                    let msg = if p.itens.is_empty() {
                        "nada a mudar".to_owned()
                    } else if sem_surpresa {
                        "conferido: gravando".to_owned()
                    } else {
                        "conferido: FALTA O SEU SIM (botão verde)".to_owned()
                    };
                    tarefas.terminar(&id, true, msg);
                    situacao.set(if p.chave.is_empty() || sem_surpresa {
                        String::new()
                    } else {
                        "Conferido, mas ainda NÃO gravado: o Diário mostrou algo diferente; veja o motivo e toque no \"✅ Sim, gravar no Diário\".".into()
                    });
                    datas_lote.set(vec![d]);
                    preparo.set(Some(p));
                    if sem_surpresa {
                        ocupado.set(false);
                        confirmar_agora();
                        return;
                    }
                }
                Err(e) => {
                    situacao.set(e.clone());
                    tarefas.terminar(&id, false, e);
                }
            }
            ocupado.set(false);
        });
    };
    let confirmar = move |_: leptos::ev::MouseEvent| confirmar_agora();
    provide_context(Lancador {
        preparar: Callback::new(move |(ops, rotulo, escopo): (Vec<Operacao>, String, String)| preparar_ops(ops, rotulo, escopo)),
        confirmar: Callback::new(move |_: ()| confirmar_agora()),
    });
    // "✖ Parar": o ensaio para antes do próximo item; o Pôr em dia, antes do próximo dia. A gravação não para no meio.
    let parar = move |_: leptos::ev::MouseEvent| {
        parar_pedido.set(true);
        situacao.set("Parando… (termina o item que está sendo conferido)".into());
        spawn_local(async move {
            let _ = chamar::<()>("diario_parar", ()).await;
        });
    };

    // Requisitos de uma aula (vermelho → verde) e os lançamentos que ela leva. Pedido do Rafael (28/11/2026): só libera
    // o "Enviar" com a chamada resolvida e o registro lido. A chamada nunca vem da cor da SED (só com a chamada a aula
    // fica branca lá): vem do Diário (feita), da marcação do professor, da repetição pedida ou do aviso da escola.
    // registro aberto na tela (o cartão se redesenha a cada mudança; sem isto o texto fechava no mesmo toque)
    let registro_aberto: RwSignal<std::collections::HashSet<String>> = RwSignal::new(std::collections::HashSet::new());
    let requisitos = move |a: &AulaDiaVisao, d: &DiaDoDiario| -> (Vec<(bool, String)>, Vec<Operacao>) {
        let k = chave(a);
        let kd = chave_dia(&d.data, a);
        let mut reqs = Vec::new();
        let mut ops = Vec::new();
        let Some(p) = planos.with(|m| m.get(&k).cloned()) else { return (reqs, ops) };
        let (hoje, agora) = (hoje_s.get_value(), agora_local());
        let feita = feitas.with(|f| f.contains(&chave_feita(&d.data, &a.turma, &a.inicio)));
        let pronta = chamadas_prontas.with(|m| m.get(&kd).cloned());
        let turma_sem = turmas_sem_chamada.with(|t| t.contains(&format!("{}|{}", d.data, escopo::turma_curta(&a.turma))));
        let aviso = avisos.with(|m| m.get(&chave_turma(a)).cloned().unwrap_or_default());
        let origem = (!p.copiar_de.is_empty()).then(|| d.aulas.iter().find(|o| chave(o) == p.copiar_de)).flatten();
        if !aviso.is_empty() {
            reqs.push((true, format!("Chamada: corrigir pelo aviso da escola ({} nome(s))", aviso.len())));
            ops.push(Operacao::FaltasPorNome { data: d.data.clone(), aula: ponta(a), nomes: aviso });
        } else if let Some(v) = pronta {
            reqs.push((true, if feita { "Chamada: a sua marcação nova (troca a do Diário)".into() } else { "Chamada marcada por você".to_owned() }));
            ops.extend(v);
        } else if let Some(o) = origem.filter(|_| p.por_cima) {
            // 28/11/2026 (terça 24/11, 15:40): o Diário mostrava "todos presentes" numa aula sem chamada salva de verdade
            // e a aula ficava branca para sempre; a chamada certa vai por cima (com o Sim)
            match copiar_da_turma(d, Some(o), a, true, &hoje, &agora) {
                Some(op) => {
                    reqs.push((
                        true,
                        if registro_lancado(d, a) && o.cor == "verde" {
                            format!("Chamada: a aula ficou BRANCA com o registro já lançado, então a chamada dela não está salva; vai a da aula das {} (verde) por cima", o.inicio)
                        } else {
                            format!("Chamada: repetir POR CIMA a da aula das {} (troca a que está no Diário)", o.inicio)
                        },
                    ));
                    ops.push(op);
                }
                None => reqs.push((false, "Chamada: esta aula ainda não começou".into())),
            }
        } else if feita {
            // 28/11/2026 (revisão; "sempre sobra uma aula"): com outra aula da MESMA matéria da turma no dia, o "feita" pode
            // ser o «todos presentes» provisório (a "Última Alteração" é da turma no dia): a cópia vai junto e o ensaio
            // decide (igual com faltas = pula sem surpresa; sem prova de salva = prévia com o Sim)
            let irma_do_cartao = d.aulas.iter().any(|o| o.inicio != a.inicio && o.turma == a.turma && o.disciplina == a.disciplina);
            match origem.filter(|_| irma_do_cartao && a.cor != "verde").and_then(|o| copiar_da_turma(d, Some(o), a, false, &hoje, &agora)) {
                Some(op) => {
                    reqs.push((true, "Chamada: parece feita; o Ordoc confere no Diário e completa se faltar".into()));
                    ops.push(op);
                }
                None => reqs.push((true, "Chamada já feita no Diário".into())),
            }
        } else if turma_sem {
            reqs.push((false, "Ninguém fez a chamada desta turma no dia: toque em \"Fazer a chamada aqui\"".into()));
        } else if let Some(o) = origem {
            let origem_feita = feitas.with(|f| f.contains(&chave_feita(&d.data, &o.turma, &o.inicio)));
            match copiar_da_turma(d, Some(o), a, p.por_cima, &hoje, &agora) {
                Some(op) => {
                    reqs.push((
                        true,
                        if origem_feita {
                            format!("Chamada: repetir a da aula das {} (feita no Diário)", o.inicio)
                        } else {
                            format!("Chamada: a mesma da aula das {} (o Ordoc confere no Diário)", o.inicio)
                        },
                    ));
                    ops.push(op);
                }
                None => reqs.push((false, "Chamada: esta aula ainda não começou".into())),
            }
        } else {
            reqs.push((false, "Falta a chamada: toque em \"Fazer a chamada aqui\" ou em \"Repetir\"".into()));
        }
        if !p.registro {
            reqs.push((true, "Registro: não vai nesta aula (desmarcado)".into()));
        } else if registro_lancado(d, a) {
            reqs.push((true, "Registro já lançado pelo Ordoc e conferido".into()));
        } else if a.cor == "verde" {
            reqs.push((true, "Registro já no Diário".into()));
        } else {
            let oc = ocorrencias.with(Clone::clone);
            let texto = textos.with(|m| m.get(&k).cloned()).map(Ok).unwrap_or_else(|| texto_registro(a, &p, &d.data, &oc));
            match texto {
                Err(e) => reqs.push((false, format!("Registro: {e}"))),
                Ok(t) if registro_visto.with(|v| v.get(&kd) == Some(&assinatura_registro(&p))) => {
                    reqs.push((true, "Registro lido por você".into()));
                    let material = material_de(a, &p, &d.data);
                    // revisão 28/11: sem "por cima": se o Diário já tiver registro nesta aula, o ensaio pula e diz
                    ops.push(Operacao::Registro { data: d.data.clone(), aula: ponta(a), texto: t, material, forcar: false });
                }
                Ok(_) if registro_visto.with(|v| v.contains_key(&kd)) => {
                    reqs.push((false, "Você trocou a aula do escopo depois de ler: toque no registro para ler de novo".into()))
                }
                Ok(_) => reqs.push((false, "Leia o registro: toque em \"Ver o texto que vai ser lançado\"".into())),
            }
        }
        (reqs, ops)
    };

    // ocorrência rápida
    let oc_turma = RwSignal::new(String::new());
    let oc_tipo = RwSignal::new(TIPOS[0].to_owned());
    let oc_texto = RwSignal::new(String::new());
    let oc_msg = RwSignal::new(String::new());
    let anotar = move |_| {
        #[derive(Serialize)]
        struct Args {
            turma: String,
            tipo: String,
            descricao: String,
        }
        let a = Args { turma: oc_turma.get_untracked(), tipo: oc_tipo.get_untracked(), descricao: oc_texto.get_untracked() };
        spawn_local(async move {
            match chamar::<String>("ocorrencia_anotar", a).await {
                Ok(m) => {
                    oc_msg.set(m);
                    oc_texto.set(String::new());
                    carregar_ocorrencias();
                }
                Err(e) => oc_msg.set(e),
            }
        });
    };

    let editar_plano = move |k: String, f: Box<dyn Fn(&mut Plano)>| {
        planos.update(|m| {
            if let Some(p) = m.get_mut(&k) {
                f(p);
            }
        });
        textos.update(|t| {
            t.remove(&k);
        });
    };

    let linha_aula = move |a: AulaDiaVisao| {
        let k = chave(&a);
        let k_abrir = k.clone();
        let titulo = format!("{}–{} · {} · {}", a.inicio, a.fim, escopo::turma_curta(&a.turma), disc_curta(&a.disciplina));
        let cor = a.cor.clone();
        let a2 = a.clone();
        let detalhes = move || {
            let k = k.clone();
            let a = a2.clone();
            let p = planos.get().get(&k).cloned();
            let d = dia.get().unwrap_or_default();
            let Some(p) = p else {
                let motivo = if a.cor == "verde" {
                    "Tudo lançado nesta aula."
                } else if !no_prazo(&d.data, &hoje_s.get_value()) {
                    "Fora do prazo do professor (5 dias): peça a regularização (Painel)."
                } else if a.cor == "grade" {
                    "A SED ainda não mostra aula neste dia (feriado, dia que não chegou ou madrugada): esta aula veio da grade da semana anterior."
                } else {
                    "Sem ação pelo app nesta aula."
                };
                return view! { <p class="meta">{motivo}</p> }.into_any();
            };
            // 20/11/2026: no lugar dos chips "copiar de", UM botão: repete a chamada já salva de outra aula da turma no
            // dia (só aulas que já começaram); o back acha qual tem chamada salva no Diário
            let (hoje, agora) = (hoje_s.get_value(), agora_local());
            let ja_feita = feitas.with(|f| f.contains(&chave_feita(&d.data, &a.turma, &a.inicio)));
            // "Repetir" agora só ESCOLHE a origem (a chamada já feita de outra aula da turma no dia); grava no "Enviar"
            let origem_repetir = origens_possiveis(&d.aulas, &a).into_iter().find(|o| ja_comecou(o, &d.data, &hoje, &agora)).map(chave);
            let chips_origem = if p.por_cima && !p.copiar_de.is_empty() {
                let hora = d.aulas.iter().find(|o| chave(o) == p.copiar_de).map(|o| o.inicio.clone()).unwrap_or_default();
                let kr = k.clone();
                view! {
                    <p class="feita">{format!("↺ Vai repetir POR CIMA a chamada da aula das {hora} (troca a que está no Diário desta aula).")}
                        " "<button class="chip" on:click=move |_| editar_plano(kr.clone(), Box::new(|p: &mut Plano| { p.copiar_de.clear(); p.por_cima = false; }))>"não repetir"</button></p>
                }.into_any()
            } else if ja_feita {
                view! { <p class="feita">"✅ Chamada já feita no Diário. (Na SED a aula continua branca até o registro.)"</p> }.into_any()
            } else if !p.copiar_de.is_empty() {
                let hora = d.aulas.iter().find(|o| chave(o) == p.copiar_de).map(|o| o.inicio.clone()).unwrap_or_default();
                let kr = k.clone();
                view! {
                    <button class="chip" on:click=move |_| editar_plano(kr.clone(), Box::new(|p: &mut Plano| { p.copiar_de.clear(); p.por_cima = false; }))>{format!("não usar a chamada das {hora}")}</button>
                }.into_any()
            } else if !ja_comecou(&a, &d.data, &hoje, &agora) {
                view! { <p class="meta">"Esta aula ainda não começou: a chamada se faz depois do início."</p> }.into_any()
            } else if let Some(o) = origem_repetir {
                let kr = k.clone();
                view! {
                    <button class="botao" on:click=move |_| { let o = o.clone(); editar_plano(kr.clone(), Box::new(move |p: &mut Plano| p.copiar_de = o.clone())) }>
                        "↺ Repetir a chamada de outra aula desta turma hoje"
                    </button>
                }.into_any()
            } else {
                view! { <p class="meta">"Só esta aula da turma hoje: use \"Fazer a chamada aqui\"."</p> }.into_any()
            };
            // 28/11/2026 (terça 24/11, 15:40): registro gravado e a aula branca = a chamada desta aula não está salva, embora
            // o Diário mostre todos presentes. O PROFESSOR escolhe qual chamada da turma vale e ela vai por cima (com o Sim).
            let outras: Vec<(String, String)> = origens_possiveis(&d.aulas, &a)
                .into_iter()
                .filter(|o| ja_comecou(o, &d.data, &hoje, &agora))
                .map(|o| (chave(o), format!("↺ Usar a chamada das {} ({})", o.inicio, disc_curta(&o.disciplina))))
                .collect();
            let ajuda_branca = (a.cor == "branco" && (ja_feita || registro_lancado(&d, &a)) && !p.por_cima && !outras.is_empty()).then(|| {
                let k = k.clone();
                view! {
                    <details class="ajuda-por-cima">
                        <summary>"⚠ A aula continua branca na SED depois do registro? Toque aqui"</summary>
                        <p class="meta">"O Diário às vezes mostra TODOS PRESENTES numa aula cuja chamada não foi salva, e o Ordoc acha que ela já está feita. Se você NÃO fez a chamada desta aula, escolha a chamada certa da turma neste dia; ela vai POR CIMA, só com o seu Sim:"</p>
                        <div class="chips">
                            {outras.into_iter().map(|(ko, rot)| {
                                let kr = k.clone();
                                view! { <button class="botao" on:click=move |_| { let ko = ko.clone(); editar_plano(kr.clone(), Box::new(move |p: &mut Plano| { p.copiar_de = ko.clone(); p.por_cima = true; })) }>{rot}</button> }
                            }).collect::<Vec<_>>()}
                        </div>
                    </details>
                }
            });
            let chips_origem = view! { {chips_origem} {ajuda_branca} }.into_any();
            let comp = escopo::componente_da_disciplina(&a.disciplina);
            let (bim, _) = escopo::semana_estimada(&d.data);
            let sems = comp.map(|c| escopo::semanas(c, bim)).unwrap_or_default();
            let n_aulas = comp.map(|c| escopo::aulas_na_semana(c, bim, p.semana)).unwrap_or(1).max(1);
            let oc = ocorrencias.get();
            let n_oc = oc.iter().filter(|o| escopo::turma_curta(&o.turma) == escopo::turma_curta(&a.turma)).count();
            let texto = textos.get().get(&k).cloned().map(Ok).unwrap_or_else(|| texto_registro(&a, &p, &d.data, &oc));
            // 28/11/2026 (Rafael: "esses campos não fazem sentido"): no lugar de Semana ◀▶ e Aula ◀▶, UMA linha dizendo
            // de qual aula do escopo o registro fala, com "anterior" e "próxima" que viram a semana sozinhos
            let passo = {
                let k = k.clone();
                move |delta: i32| {
                    let sems = sems.clone();
                    let k = k.clone();
                    move |_| {
                        let sems = sems.clone();
                        editar_plano(k.clone(), Box::new(move |p: &mut Plano| {
                            let n_sem = |s: u32| comp.map(|c| escopo::aulas_na_semana(c, bim, s)).unwrap_or(1).max(1);
                            let i = sems.iter().position(|s| *s == p.semana).unwrap_or(0);
                            if delta > 0 {
                                if p.aula < n_sem(p.semana) {
                                    p.aula += 1;
                                } else if i + 1 < sems.len() {
                                    p.semana = sems[i + 1];
                                    p.aula = 1;
                                }
                            } else if p.aula > 1 {
                                p.aula -= 1;
                            } else if i > 0 {
                                p.semana = sems[i - 1];
                                p.aula = n_sem(p.semana);
                            }
                        }))
                    }
                }
            };
            let (k1, k3, k4) = (k.clone(), k.clone(), k.clone());
            let (reqs, ops_aula) = requisitos(&a, &d);
            let req_chamada = reqs.first().cloned();
            let req_registro = reqs.get(1).cloned();
            let kd = chave_dia(&d.data, &a);
            let (kd1, kd2) = (kd.clone(), kd.clone());
            let rot_aula = format!("{} {}", a.inicio, disc_curta(&a.disciplina));
            let (classe_sed, ic_sed, cor_sed, falta_sed) = situacao_sed(&d, &a, ja_feita);
            view! {
                <div class="acoes-aula">
                    <p class=format!("selo-sed grande {classe_sed}")>{format!("{ic_sed} Agora na {cor_sed}")}<small>{falta_sed}</small></p>
                    <div class=classe_req("campo-req", req_chamada.as_ref().map(|r| r.0))>
                        <h4>{match &req_chamada { Some((true, t)) => format!("✅ {t}"), Some((false, t)) => format!("⛔ {t}"), None => "Chamada".to_owned() }}</h4>
                        {chips_origem}
                    </div>
                    {p.registro.then(|| view! {
                        <p class="meta">{format!("📖 Registro do escopo: semana {}, aula {} de {} (troque em Mais opções)", p.semana, p.aula, n_aulas)}</p>
                        {
                            // 28/11/2026: o que o Diário mostrou do Material Digital desta disciplina (visto num ensaio)
                            let mv = material_visto(&d, &a).cloned();
                            let com: Vec<String> = mv.as_ref().map(opcoes_com_tarefa).unwrap_or_default();
                            let (k5, k6) = (k.clone(), k.clone());
                            match mv {
                                Some(m) if com.is_empty() => view! {
                                    <p class="meta tarefa-sp">{format!("📘 Sem Tarefa SP nesta disciplina: o Diário não mostrou tarefa disponível (visto em {}).", data_curta(&m.data))}</p>
                                }.into_any(),
                                Some(_) => {
                                    let escolhido = if p.material_escolhido.is_empty() { com[0].clone() } else { p.material_escolhido.clone() };
                                    view! {
                                        <div class="tarefa-sp">
                                            <label class="chip" class:sel=p.tarefa><input type="checkbox" prop:checked=p.tarefa
                                                on:change=move |ev| { let v = event_target_checked(&ev); editar_plano(k5.clone(), Box::new(move |p: &mut Plano| p.tarefa = v)) }/>
                                                " enviar Tarefa SP junto"</label>
                                            {p.tarefa.then(|| view! {
                                                <label class="meta">"Qual tarefa: "
                                                    <select on:change=move |ev| { let v = event_target_value(&ev); editar_plano(k6.clone(), Box::new(move |p: &mut Plano| p.material_escolhido = v.clone())) }>
                                                        {com.iter().map(|t| view! { <option value=t.clone() selected=*t == escolhido>{t.clone()}</option> }).collect::<Vec<_>>()}
                                                    </select>
                                                </label>
                                            })}
                                        </div>
                                    }.into_any()
                                }
                                None => view! {
                                    <label class="chip" class:sel=p.tarefa><input type="checkbox" prop:checked=p.tarefa
                                        on:change=move |ev| { let v = event_target_checked(&ev); editar_plano(k5.clone(), Box::new(move |p: &mut Plano| p.tarefa = v)) }/>
                                        " enviar Tarefa SP (o Ordoc confere no Diário se há tarefa; sem tarefa, vai só o texto)"</label>
                                }.into_any(),
                            }
                        }
                        {match texto {
                            Ok(t) => view! {
                                <details class=classe_req("campo-req", req_registro.as_ref().map(|r| r.0)) prop:open=registro_aberto.with(|r| r.contains(&kd))>
                                    <summary on:click={ let assin = assinatura_registro(&p); move |ev: leptos::ev::MouseEvent| {
                                        ev.prevent_default();
                                        registro_aberto.update(|r| { if !r.remove(&kd1) { r.insert(kd1.clone()); } });
                                        registro_visto.update(|v| { v.insert(kd1.clone(), assin.clone()); });
                                    } }>{match &req_registro { Some((true, _)) => "✅ Registro lido (toque para ver de novo)".to_owned(), Some((false, t)) => format!("⛔ Ver o texto que vai ser lançado ({})", t.to_lowercase()), None => "Ver o texto que vai ser lançado".to_owned() }}</summary>
                                    <textarea class="registro" rows="8" prop:value=t
                                        on:change={ let assin = assinatura_registro(&p); move |ev| {
                                            // ao sair do campo (on:input redesenhava o cartão a cada letra e o teclado fechava)
                                            let v = event_target_value(&ev);
                                            registro_visto.update(|r| { r.insert(kd2.clone(), assin.clone()); });
                                            textos.update(|m| { m.insert(k4.clone(), v); });
                                        } }></textarea>
                                </details>
                            }.into_any(),
                            Err(e) => view! { <p class="erro">{e}</p> }.into_any(),
                        }}
                    })}
                    <BotaoLancar escopo=format!("aula:{kd}") rotulo=format!("✅ Sim, enviar esta aula ao Diário ({rot_aula})") reqs=reqs ops=ops_aula/>
                    // 28/11/2026 (Rafael: "apenas as opções necessárias"): o resto fica aqui, fechado (nenhum comando sumiu)
                    <details class="mais-opcoes">
                        <summary>"⚙️ Mais opções desta aula"</summary>
                    {
                        let kt = chave_turma(&a);
                        let kt2 = kt.clone();
                        let n_aulas_turma = d.aulas.iter().filter(|o| chave_turma(o) == kt).count();
                        // sem chamada nenhuma da turma no dia não há o que corrigir: a lista da AOE se cola em
                        // "Fazer a chamada aqui" (28/11/2026: duas caixas iguais confundiam)
                        let tem_chamada = d.aulas.iter().any(|o| chave_turma(o) == kt && (o.cor == "verde" || o.cor == "amarelo"));
                        let n = Memo::new(move |_| avisos.with(|m| m.get(&kt2).map_or(0, Vec::len)));
                        let kt3 = kt.clone();
                        let kt4 = kt.clone();
                        if !tem_chamada && n.get_untracked() == 0 {
                            ().into_any()
                        } else { view! {
                            <details class="aviso-escola" open=move || { n.get() > 0 }>
                                <summary>"A escola mandou corrigir a chamada já feita? (quem faltou)"</summary>
                                <p class="meta">"Cole o aviso: uma linha por nome, em maiúsculas. Os nomes ficam só neste aparelho e são procurados na turma dentro do Diário; vale para as "{n_aulas_turma}" aula(s) desta turma no dia (o resto da turma fica presente). Nada é gravado sem o seu Sim."</p>
                                <textarea rows="5" on:input=move |ev| {
                                    let nomes = nomes_do_aviso(&event_target_value(&ev));
                                    let k = kt3.clone();
                                    avisos.update(|m| { if nomes.is_empty() { m.remove(&k); } else { m.insert(k, nomes); } });
                                }></textarea>
                                <p class="meta">{move || match n.get() { 0 => "Nenhum nome lido ainda.".to_owned(), k => format!("{k} nome(s) lido(s): na prévia aparecem as faltas de cada aula da turma.") }}</p>
                                {move || (n.get() > 0).then(|| { let k = kt4.clone(); view! {
                                    <button class="chip" on:click=move |_| { let k = k.clone(); avisos.update(|m| { m.remove(&k); }); }>"limpar o aviso"</button>
                                } })}
                            </details>
                        }.into_any() }
                    }
                    <h4>
                        <label><input type="checkbox" prop:checked=p.registro
                            on:change=move |ev| { let v = event_target_checked(&ev); editar_plano(k1.clone(), Box::new(move |p: &mut Plano| p.registro = v)) }/>
                        " Registro da aula"</label>
                    </h4>
                    {p.registro.then(|| view! {
                        <div class="conteudo-escopo">
                            <p>"📖 O registro fala da "<b>{format!("semana {}, aula {} de {}", p.semana, p.aula, n_aulas)}</b>" do escopo."</p>
                            <p class="meta">"Se a turma está em outra aula do material, troque:"</p>
                            <div class="chips">
                                <button class="chip" on:click=passo(-1)>"◀ Aula anterior"</button>
                                <button class="chip" on:click=passo(1)>"Próxima aula ▶"</button>
                            </div>
                        </div>
                        <div class="chips">
                            {(n_oc > 0).then(|| view! {
                                <label class="chip" class:sel=p.incluir_ocorrencias><input type="checkbox" prop:checked=p.incluir_ocorrencias
                                    on:change=move |ev| { let v = event_target_checked(&ev); editar_plano(k3.clone(), Box::new(move |p: &mut Plano| p.incluir_ocorrencias = v)) }/>
                                    {format!(" incluir {n_oc} ocorrência(s) com o horário")}</label>
                            })}
                        </div>
                    })}
                    </details>
                </div>
            }
            .into_any()
        };
        let pendente = a.cor != "verde";
        let painel = {
            let a = a.clone();
            let ka = chave(&a);
            move || {
                let d = dia.get()?;
                let pode = no_prazo(&d.data, &hoje_s.get_value()) && a.cor != "grade" && a.cor != "vermelho";
                (pode && (a.cor != "verde" || aberta.get() == ka)).then(|| {
                    let irmas: Vec<AulaDiaVisao> = d
                        .aulas
                        .iter()
                        .filter(|o| chave_turma(o) == chave_turma(&a) && o.inicio != a.inicio && o.cor != "grade" && o.cor != "vermelho" && o.cor != "verde")
                        .cloned()
                        .collect();
                    let a3 = a.clone();
                    let chamada_req = Signal::derive(move || dia.with(|d| d.as_ref().and_then(|d| requisitos(&a3, d).0.first().map(|r| r.0))));
                    view! { <PainelAula aula=a.clone() data=d.data.clone() datas_lote=datas_lote plano=planos.get_untracked().get(&chave(&a)).cloned() irmas=irmas chamada_req=chamada_req/> }
                })
            }
        };
        view! {
            <li class=cor_classe(&cor)>
                <button class="aula-linha" on:click=move |_| aberta.update(|x| { *x = if *x == k_abrir { String::new() } else { k_abrir.clone() } })>
                    <span class="aula-titulo">{titulo}</span>
                    {
                        let (tf, hf) = (a.turma.clone(), a.inicio.clone());
                        move || {
                            let kf = chave_feita(&data.get(), &tf, &hf);
                            feitas.with(|f| f.contains(&kf)).then(|| view! { <span class="selo-feita">"✅ chamada"</span> })
                        }
                    }
                    {
                        let (a4, tf, hf) = (a.clone(), a.turma.clone(), a.inicio.clone());
                        move || {
                            let salva = feitas.with(|f| f.contains(&chave_feita(&data.get(), &tf, &hf)));
                            dia.with(|d| d.as_ref().map(|d| {
                                let (classe, ic, cor_t, falta) = situacao_sed(d, &a4, salva);
                                view! { <span class=format!("selo-sed {classe}")>{format!("{ic} {cor_t}")}<small>{falta}</small></span> }
                            }))
                        }
                    }
                </button>
                {painel}
                {
                    let ka = chave(&a);
                    move || (pendente || aberta.get() == ka).then(detalhes.clone())
                }
            </li>
        }
    };


    view! {
        <section class="tela-diario">
            <div class="barra-dia">
                <button class="seta-dia" aria-label="dia anterior" on:click=move |_| ir_para(mudar_dia(&data.get_untracked(), -1))>"◀"</button>
                <label class="dia">
                    <span>{move || data_extenso(&data.get())}</span>
                    <input type="date" prop:value=move || data.get() on:change=move |ev| ir_para(event_target_value(&ev))/>
                </label>
                <button class="seta-dia" aria-label="próximo dia" on:click=move |_| ir_para(mudar_dia(&data.get_untracked(), 1))>"▶"</button>
                <button class="chip" on:click=move |_| ir_para(hoje_s.get_value())>"Hoje"</button>
                <button class="chip" title="ler de novo na SED" disabled=move || carregando.get() on:click=move |_| carregar()>"↻"</button>
            </div>
            <div class="acoes-dia">
                <button class="botao primario" disabled=move || ocupado.get() on:click=por_em_dia>
                    "Pôr em dia (5 dias do prazo)"
                </button>
            </div>
            {move || match perfil.get() {
                Some(p) if p.is_empty() => view! {
                    <div class="pergunta-perfil">
                        <p><b>"Com qual perfil você entra no Diário?"</b>" O Ordoc escolhe sozinho depois do login."</p>
                        <div class="chips grandes">
                            <button class="botao primario" on:click=move |_| escolher_perfil("Professor")>"Professor"</button>
                            <button class="botao primario" on:click=move |_| escolher_perfil("Professor Eventual")>"Professor - Aula Eventual"</button>
                        </div>
                    </div>
                }.into_any(),
                Some(p) => view! {
                    <p class="meta">"Perfil no Diário: "<b>{p}</b>" "
                        <button class="chip" on:click=move |_| perfil.set(Some(String::new()))>"trocar"</button></p>
                }.into_any(),
                None => ().into_any(),
            }}
            {move || (!situacao.get().is_empty()).then(|| view! {
                <p class="situacao">{situacao.get()}
                    {move || (ocupado.get() && !gravando.get()).then(|| view! { " "<button class="chip parar" on:click=parar>"✖ Parar"</button> })}
                    {move || situacao.get().contains("Abrir VPN do celular").then(|| view! { " "<button class="chip" on:click=move |_| {
                        spawn_local(async move { let _ = chamar::<()>("abrir_ajustes_vpn", ()).await; });
                    }>"🔒 Abrir VPN do celular"</button> })}
                </p>
            })}
            {move || preparo.get().filter(|_| escopo_preparo.get() == "lote").map(|p| view! {
                <div class="confirmar" id="confirmar-diario">
                    <p><b>{p.pergunta.clone()}</b></p>
                    <div class="chips">
                        {(!p.chave.is_empty()).then(|| view! {
                            <button class="botao primario" disabled=move || ocupado.get() on:click=confirmar>"Sim, lançar"</button>
                        })}
                        <button class="botao" on:click=move |_| preparo.set(None)>{if p.chave.is_empty() { "Fechar" } else { "Cancelar" }}</button>
                    </div>
                    <ul>{p.itens.iter().cloned().map(|i| view! { <li><b>{i.rotulo}</b>": "{i.ficaria}</li> }).collect::<Vec<_>>()}</ul>
                    {
                        // as turmas sem chamada nenhuma já estão no cartão "Chamadas que faltam": não repete aqui
                        let outros: Vec<String> = p.pulados.iter().filter(|x| !x.contains("Chamadas que faltam")).cloned().collect();
                        let sem = p.pulados.len() - outros.len();
                        view! {
                            {(sem > 0).then(|| view! { <p class="meta">{format!("{sem} chamada(s) esperam você no cartão \"Chamadas que faltam\", logo abaixo.")}</p> })}
                            {(!outros.is_empty()).then(|| view! {
                                <p class="meta">"Não entram neste sim (motivo de cada um):"</p>
                                <ul class="meta">{outros.into_iter().map(|x| view! { <li>{x}</li> }).collect::<Vec<_>>()}</ul>
                            })}
                        }
                    }
                </div>
            })}
            <ul class="resultado">{move || resultado.get().into_iter().map(|r| view! { <li>{r}</li> }).collect::<Vec<_>>()}</ul>
            <ChamadasQueFaltam datas_lote=datas_lote/>
            {move || carregando.get().then(|| view! { <p class="carregando">"Lendo as suas aulas do dia na SED. Pode usar o app enquanto isso: o aviso aparece no topo. Se pedir login, entre e o Ordoc continua sozinho."</p> })}
            {move || dia.get().filter(|d| !d.aviso.is_empty()).map(|d| view! { <p class="erro">{d.aviso}</p> })}
            {move || dia.get().map(|d| {
                let mut escolas: Vec<String> = d.turmas.iter().map(|(e, _)| e.clone()).chain(d.aulas.iter().map(|a| a.escola.clone())).collect();
                escolas.sort();
                escolas.dedup();
                let fe = filtro_escola.get();
                let mut turmas: Vec<(String, bool)> = d
                    .turmas
                    .iter()
                    .filter(|(e, _)| fe.is_empty() || *e == fe)
                    .map(|(_, t)| escopo::turma_curta(t))
                    .map(|t| { let tem = d.aulas.iter().any(|a| escopo::turma_curta(&a.turma) == t); (t, tem) })
                    .collect();
                turmas.sort();
                turmas.dedup();
                let ft = filtro_turma.get();
                view! {
                    {(escolas.len() > 1).then(|| view! {
                        <div class="chips">
                            <button class="chip" class:sel=fe.is_empty() on:click=move |_| filtro_escola.set(String::new())>"Todas as escolas"</button>
                            {escolas.into_iter().map(|e| { let e2 = e.clone(); let sel = fe == e;
                                view! { <button class="chip" class:sel=sel on:click=move |_| { filtro_escola.set(e2.clone()); filtro_turma.set(String::new()); }>{e.chars().take(34).collect::<String>()}</button> }
                            }).collect::<Vec<_>>()}
                        </div>
                    })}
                    <div class="chips turmas">
                        <button class="chip" class:sel=ft.is_empty() on:click=move |_| filtro_turma.set(String::new())>"Todas"</button>
                        {turmas.into_iter().map(|(t, tem)| { let t2 = t.clone(); let sel = ft == t;
                            view! { <button class="chip turma" class:sel=sel class:sem-aula=!tem on:click=move |_| filtro_turma.set(t2.clone())>{t}</button> }
                        }).collect::<Vec<_>>()}
                    </div>
                }
            })}
            {move || carregando.get().then(|| view! {
                <p class="resumo-sed lendo">"⏳ Lendo a SED deste dia… as cores aparecem quando a leitura terminar."</p>
            })}
            {move || dia.get().filter(|d| !d.aulas.is_empty() && d.data == data.get() && !carregando.get()).map(|d| {
                let todas = d.aulas.iter().all(|a| a.cor == "verde");
                view! {
                    <p class=if todas { "resumo-sed tudo-verde" } else { "resumo-sed" }>
                        {if todas { "✅ Dia todo LANÇADO na SED: ".to_owned() } else { "Na SED: ".to_owned() }}
                        <b>{resumo_sed(&d.aulas)}</b>
                        <small>{if d.lido_em.is_empty() { String::new() } else { format!(" (lido às {}; ↻ lê de novo)", d.lido_em) }}</small>
                    </p>
                }
            })}
            <ul class="aulas-dia">
                {move || {
                    let v = visiveis();
                    if v.is_empty() && !carregando.get() {
                        view! { <li class="meta">"Nenhuma aula sua neste dia (ou a SED ainda não mostra o dia)."</li> }.into_any()
                    } else {
                        v.into_iter().map(linha_aula).collect::<Vec<_>>().into_any()
                    }
                }}
            </ul>

            <details class="ocorrencia">
                <summary>"Anotar ocorrência agora"</summary>
                <div class="chips">
                    {move || {
                        let mut ts: Vec<String> = dia.get().map(|d| d.aulas.iter().map(|a| escopo::turma_curta(&a.turma)).collect()).unwrap_or_default();
                        ts.sort();
                        ts.dedup();
                        ts.into_iter().map(|t| { let t2 = t.clone();
                            view! { <button class="chip turma" class:sel=move || oc_turma.get() == t2 on:click={ let t3 = t.clone(); move |_| oc_turma.set(t3.clone()) }>{t.clone()}</button> }
                        }).collect::<Vec<_>>()
                    }}
                </div>
                <div class="chips">
                    {TIPOS.into_iter().map(|t| view! { <button class="chip" class:sel=move || oc_tipo.get() == t on:click=move |_| oc_tipo.set(t.to_owned())>{t}</button> }).collect::<Vec<_>>()}
                </div>
                <div class="chips">
                    {FRASES.into_iter().map(|f| view! { <button class="chip" class:sel=move || oc_texto.get() == f on:click=move |_| oc_texto.set(f.to_owned())>{f}</button> }).collect::<Vec<_>>()}
                </div>
                <textarea rows="2" placeholder="ou escreva (opcional)" prop:value=move || oc_texto.get() on:input=move |ev| oc_texto.set(event_target_value(&ev))></textarea>
                <button class="botao primario" disabled=move || oc_turma.get().is_empty() || oc_texto.get().trim().is_empty() on:click=anotar>"Anotar com a hora de agora"</button>
                <p class="meta">{move || oc_msg.get()}</p>
                <ul>{move || ocorrencias.get().into_iter().map(|o| view! { <li>{format!("{} · {} · {}: {}", o.hora, escopo::turma_curta(&o.turma), o.tipo, o.descricao)}</li> }).collect::<Vec<_>>()}</ul>
                <p class="meta">"Fica só neste aparelho, cifrado. Entra no registro só se você marcar."</p>
            </details>
            // 28/11/2026 (Rafael): no fim do dia, UM botão para enviar as chamadas e os registros de todas as aulas do dia,
            // liberado quando todas estão verdes nos requisitos (o "Sim" aparece logo abaixo dele)
            {move || dia.get().map(|d| {
                let (hoje, agora) = (hoje_s.get_value(), agora_local());
                if !no_prazo(&d.data, &hoje) {
                    return ().into_any();
                }
                let vis = visiveis();
                let pend: Vec<&AulaDiaVisao> = vis
                    .iter()
                    .filter(|a| a.cor != "verde" && a.cor != "grade" && a.cor != "vermelho" && ja_comecou(a, &d.data, &hoje, &agora))
                    .collect();
                if pend.is_empty() {
                    return ().into_any();
                }
                let mut ops = Vec::new();
                let mut faltam = 0;
                let mut linhas: Vec<(bool, String)> = Vec::new();
                for a in &pend {
                    let (r, o) = requisitos(*a, &d);
                    let falta: Vec<String> = r.iter().filter(|x| !x.0).map(|x| x.1.clone()).collect();
                    let salva = feitas.with(|f| f.contains(&chave_feita(&d.data, &a.turma, &a.inicio)));
                    let (_, ic, cor_t, _) = situacao_sed(&d, a, salva);
                    let nome = format!("{} · {} · {} ({ic} {cor_t})", a.inicio, escopo::turma_curta(&a.turma), disc_curta(&a.disciplina));
                    if falta.is_empty() {
                        linhas.push((true, format!("✅ {nome}: pronta")));
                    } else {
                        faltam += 1;
                        linhas.push((false, format!("⛔ {nome}: {}", falta.join("; "))));
                    }
                    ops.extend(o);
                }
                let n = pend.len();
                let reqs = if faltam > 0 {
                    vec![(false, format!("{faltam} de {n} aula(s) ainda têm item em vermelho (veja em cada aula acima)"))]
                } else {
                    vec![(true, format!("As {n} aula(s) do dia estão prontas"))]
                };
                view! {
                    <section class="cartao lancar-dia" aria-label="Enviar o dia todo">
                        <h3>{format!("📤 Enviar o dia todo ({})", data_extenso(&d.data))}</h3>
                        <p class="meta">"Chamadas e registros de todas as aulas do dia, de uma vez. Aulas que ainda não começaram ficam para depois."</p>
                        <ul class="lista-req">
                            {linhas.into_iter().map(|(ok, t)| view! { <li class=classe_req("campo-req", Some(ok))>{t}</li> }).collect::<Vec<_>>()}
                        </ul>
                        <BotaoLancar escopo=format!("dia:{}", d.data) rotulo=format!("✅ Sim, enviar as {n} aulas do dia ao Diário") reqs=reqs ops=ops/>
                    </section>
                }.into_any()
            })}
        </section>
    }
}

/// Chamada e registro de UMA aula, como no Diário oficial (pedido do Rafael em 20/11/2026: "uma tela dentro do
/// Ordoc para fazer a chamada, editar se precisar" e "ver o conteúdo do registro"). Cada leitura do portal só com o
/// toque. A lista (número e nome) vem do Diário e fica SÓ nesta tela: some ao fechar, nunca vai a disco, log ou IA.
/// Aula sem chamada salva vem sem marca nenhuma: o professor marca C ou F (ou "os demais como C"); o Salvar só libera
/// com todos marcados, e grava só com o Sim, como no Diário (Salvar e confirmar).
/// "📋 Chamadas que faltam" (28/11/2026): depois do Pôr em dia, as turmas sem chamada nenhuma no dia, uma de cada
/// vez. "Fazer a chamada" abre a lista da turma já lida no Diário; o professor marca (quem faltou, quem veio ou olhando
/// a foto do caderno) e a mesma chamada vai para todas as aulas da turma no dia, com o "sim".
#[component]
fn ChamadasQueFaltam(datas_lote: RwSignal<Vec<String>>) -> impl IntoView {
    let EstadoDiario { chamadas_faltam, dias_lidos, chamadas_prontas, .. } = expect_context::<EstadoDiario>();
    let aberto = RwSignal::new(None::<usize>);
    let hoje = hoje_local();
    view! {
        {move || {
            let grupos = chamadas_faltam.get();
            (!grupos.is_empty()).then(|| {
                let n = grupos.len();
                let hoje = hoje.clone();
                view! {
                    <section class="cartao chamadas-faltam" aria-label="Chamadas que faltam">
                        <h3>{format!("📋 Chamadas que faltam ({n})")}</h3>
                        <p class="explica">"Nestas turmas ninguém fez a chamada no dia. O Ordoc não inventa presença: faça a chamada UMA vez e ela vale para todas as aulas da turma naquele dia."</p>
                        <ul class="grupos-chamada">
                            {grupos.into_iter().enumerate().map(|(i, g)| {
                                let primeira = g.aulas[0].clone();
                                let turma_c = escopo::turma_curta(&primeira.turma);
                                let irmas: Vec<AulaDiaVisao> = g.aulas[1..].to_vec();
                                let quais = g.aulas.iter().map(|a| format!("{} {}", a.inicio.get(..5).unwrap_or(&a.inicio), disc_curta(&a.disciplina))).collect::<Vec<_>>().join(" · ");
                                let resta = dias_restantes(&g.data, &hoje);
                                let plano = dias_lidos.with_untracked(|d| d.iter().find(|x| x.data == g.data).and_then(|x| planos_iniciais(x, &hoje).get(&chave(&primeira)).cloned()));
                                let data = g.data.clone();
                                view! {
                                    <li class="grupo-chamada" class:aberto=move || aberto.get() == Some(i)>
                                        <div class="grupo-cab">
                                            <div>
                                                <b class="mono">{escopo::turma_curta(&primeira.turma)}</b>" · "{data_extenso(&g.data)}
                                                <span class="meta">{format!(" · {} aula(s): {quais}", g.aulas.len())}</span>
                                                <span class=if resta <= 1 { "prazo urgente" } else { "prazo" }>
                                                    {if resta <= 0 { "último dia para lançar".to_owned() } else { format!("{} dia(s) para lançar", resta + 1) }}
                                                </span>
                                            </div>
                                            <button class="botao primario" on:click=move |_| aberto.update(|a| *a = if *a == Some(i) { None } else { Some(i) })>
                                                {move || if aberto.get() == Some(i) { "▴ Fechar" } else { "✍️ Fazer a chamada" }}
                                            </button>
                                        </div>
                                        <Show when=move || aberto.get() == Some(i)>
                                            <PainelAula aula=primeira.clone() data=data.clone() datas_lote=datas_lote plano=plano.clone() irmas=irmas.clone() abrir_ja=true/>
                                        </Show>
                                        {
                                            let chaves: Vec<String> = g.aulas.iter().map(|x| chave_dia(&g.data, x)).collect();
                                            let esc = format!("grupo:{}|{}", g.data, turma_c);
                                            move || {
                                                let ops: Vec<Operacao> = chamadas_prontas.with(|m| chaves.iter().filter_map(|k| m.get(k)).flatten().cloned().collect());
                                                (!ops.is_empty()).then(|| view! {
                                                    <BotaoLancar escopo=esc.clone() rotulo="✅ Sim, enviar esta chamada ao Diário".to_owned()
                                                        reqs=vec![(true, "Chamada marcada por você".to_owned())] ops=ops/>
                                                })
                                            }
                                        }
                                    </li>
                                }
                            }).collect::<Vec<_>>()}
                        </ul>
                        <p class="meta">"Depois de enviar as chamadas, toque em Pôr em dia de novo: o que ainda faltar entra num sim só."</p>
                    </section>
                }
            })
        }}
    }
}

/// Dias que faltam para fechar a janela do professor (5 dias corridos contando o dia da aula; 0 = último dia).
/// O aviso/erro do back é de sessão vencida (pedir login): os outros dias dariam o mesmo.
fn pede_login(txt: &str) -> bool {
    let t = txt.to_lowercase();
    t.contains("entrar no portal") || t.contains("faça o login") || t.contains("não consegui entrar")
}

fn dias_restantes(data: &str, hoje: &str) -> i64 {
    (0..=4).find(|k| mudar_dia(hoje, -k) == data).map_or(0, |k| 4 - k)
}

#[component]
fn PainelAula(
    aula: AulaDiaVisao,
    data: String,
    datas_lote: RwSignal<Vec<String>>,
    plano: Option<Plano>,
    irmas: Vec<AulaDiaVisao>,
    /// Abre a lista da chamada logo ao aparecer (cartão "Chamadas que faltam").
    #[prop(optional)]
    abrir_ja: bool,
    /// Requisito "chamada" desta aula (vermelho/verde no próprio botão); sem ele, botão comum.
    #[prop(optional)]
    chamada_req: Option<Signal<Option<bool>>>,
) -> impl IntoView {
    let EstadoDiario { preparo, situacao, ocupado, chamadas_prontas, .. } = expect_context::<EstadoDiario>();
    let lancador = expect_context::<Lancador>();
    let _ = datas_lote;
    let lista: RwSignal<Option<Vec<AlunoT>>> = RwSignal::new(None);
    let marcas: RwSignal<HashMap<String, char>> = RwSignal::new(HashMap::new());
    let info = RwSignal::new(String::new());
    let lendo = RwSignal::new(false);
    let reg: RwSignal<Option<String>> = RwSignal::new(None);
    let reg_info = RwSignal::new(String::new());
    // havia registro salvo no horário quando o professor abriu (editar não reenvia a Tarefa SP)
    let reg_existia = RwSignal::new(false);
    let a = StoredValue::new(aula);
    let data = StoredValue::new(data);
    let plano = StoredValue::new(plano);
    // a mesma chamada vale para as outras aulas da turma NO MESMO DIA (como o menu de horários do Diário oficial);
    // "só esta aula" desliga
    let irmas = StoredValue::new(irmas);
    let so_esta = RwSignal::new(false);

    // marcar depois de preparar derruba a prévia: o Sim vale só para o que foi conferido
    let mexeu = move || {
        if preparo.with_untracked(|p| p.as_ref().is_some_and(|p| !p.chave.is_empty())) {
            preparo.set(None);
            situacao.set("Você mudou a chamada: toque em Salvar de novo para conferir.".into());
        }
    };

    let abrir_chamada_agora = move || {
        #[derive(Serialize)]
        struct Args {
            alvo: Alvo,
            data: String,
            horario: String,
        }
        if lendo.get_untracked() {
            return;
        }
        let p = ponta(&a.get_value());
        lendo.set(true);
        info.set("Abrindo a turma no Diário (uma leitura, sem gravar nada)...".into());
        spawn_local(async move {
            match chamar::<ListaT>("diario_lista_turma", Args { alvo: p.alvo, data: data.get_value(), horario: p.horario }).await {
                Ok(l) => {
                    let m: HashMap<String, char> = l
                        .alunos
                        .iter()
                        .filter_map(|x| x.marca.as_deref().and_then(|c| c.chars().next()).map(|c| (x.numero.clone(), c)))
                        .collect();
                    info.set(if l.sem_lancamento {
                        "Sem chamada salva nesta aula: marque C (compareceu) ou F (faltou) em cada um.".to_owned()
                    } else {
                        format!("Chamada salva no Diário ({}). Mude o que precisar e salve.", l.ultima_alteracao)
                    });
                    marcas.set(m);
                    lista.set(Some(l.alunos));
                }
                Err(e) => info.set(e),
            }
            lendo.set(false);
        });
    };

    let abrir_chamada = move |_: leptos::ev::MouseEvent| abrir_chamada_agora();
    if abrir_ja {
        abrir_chamada_agora();
    }
    // Foto do caderno de chamada (a AOE manda pelo WhatsApp): só para o professor OLHAR enquanto marca. Fica na memória
    // da tela (endereço blob: local); nunca vai a disco, rede, IA nem log. Ao fechar o painel, é apagada.
    let foto: RwSignal<Option<String>> = RwSignal::new(None);
    let foto_grande = RwSignal::new(false);
    let soltar_foto = move || {
        if let Some(u) = foto.get_untracked() {
            let _ = web_sys::Url::revoke_object_url(&u);
        }
        foto.set(None);
    };
    on_cleanup(move || {
        if let Some(u) = foto.try_get_untracked().flatten() {
            let _ = web_sys::Url::revoke_object_url(&u);
        }
    });
    // editor da foto (lápis, aproximar, ler a área marcada no aparelho)
    let editor_aberto = RwSignal::new(false);
    let aplicar_foto = Callback::new(move |r: crate::foto_chamada::ResultadoFoto| {
        // revisão 28/11/2026: quem a foto não decidiu fica SEM marca (o "Guardar" trava até o professor marcar), e a
        // mensagem diz de quem a foto TROCOU a marca que já estava na lista
        let ativos: Vec<String> = lista.with_untracked(|l| {
            l.as_ref().map(|v| v.iter().filter(|x| !x.dispensado).map(|x| x.numero.clone()).collect()).unwrap_or_default()
        });
        let (mut trocados, mut sem): (Vec<String>, usize) = (Vec::new(), 0);
        marcas.update(|m| {
            for n in &ativos {
                let novo = if r.faltas.contains(n) {
                    Some('F')
                } else if r.presentes.contains(n) {
                    Some('C')
                } else {
                    None
                };
                match novo {
                    Some(c) => {
                        if m.get(n).is_some_and(|a| *a != c) {
                            trocados.push(n.clone());
                        }
                        m.insert(n.clone(), c);
                    }
                    None => {
                        m.remove(n);
                        sem += 1;
                    }
                }
            }
        });
        let mut t = format!(
            "📷 Pela foto: {} falta(s) e {} presença(s) marcadas. Confira na lista antes de guardar.",
            r.faltas.len(),
            r.presentes.len()
        );
        if !trocados.is_empty() {
            t.push_str(&format!(" A foto TROCOU a marca que já estava nos nº {}: confira.", trocados.join(", ")));
        }
        if !r.duvidas.is_empty() {
            t.push_str(&format!(" Dúvida na foto (marca confusa ou aluno em duas linhas): nº {}.", r.duvidas.join(", ")));
        }
        if sem > 0 {
            t.push_str(&format!(" {sem} aluno(s) ficaram SEM marca: marque à mão antes de guardar."));
        }
        if !r.nao_reconhecidas.is_empty() {
            t.push_str(&format!(" Linhas da foto que não casaram com a turma: {}.", r.nao_reconhecidas.join(", ")));
        }
        info.set(t);
        mexeu();
    });
    let escolher_foto = move |ev: leptos::ev::Event| {
        use wasm_bindgen::JsCast;
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
        let Some(arq) = input.files().and_then(|l| l.get(0)) else { return };
        soltar_foto();
        if let Ok(u) = web_sys::Url::create_object_url_with_blob(&arq) {
            foto.set(Some(u));
            foto_grande.set(false);
        }
        input.set_value("");
    };
    // jeito rápido (28/11/2026): veio quase todo mundo = todos C e toca o F de quem faltou; veio pouca gente = todos F
    // e toca o C de quem veio. Nada é salvo sem conferir a contagem e o "sim".
    let todos = move |c: char| {
        let ativos: Vec<String> = lista.with_untracked(|l| {
            l.as_ref().map(|v| v.iter().filter(|x| !x.dispensado).map(|x| x.numero.clone()).collect()).unwrap_or_default()
        });
        marcas.update(|m| {
            for n in ativos {
                m.insert(n, c);
            }
        });
        info.set(if c == 'C' {
            "Todos ficaram com C (presentes). Agora toque no F de quem FALTOU.".into()
        } else {
            "Todos ficaram com F (faltaram). Agora toque no C de quem VEIO.".into()
        });
        mexeu();
    };

    // Lista da AOE colada (WhatsApp): casa os nomes (ou números) com a turma AQUI, na memória da tela; quem está na
    // lista recebe a marca escolhida (F = a lista é de quem faltou; C = de quem veio) e o resto a outra. Nada sai do
    // aparelho; o que não casou aparece para o professor marcar à mão.
    let colar_aberto = RwSignal::new(false);
    let lista_colada = RwSignal::new(String::new());
    let lista_de = RwSignal::new('F');
    let aplicar_lista = move |_: leptos::ev::MouseEvent| {
        let (nomes, numeros) = ler_lista_colada(&lista_colada.get_untracked());
        if nomes.is_empty() && numeros.is_empty() {
            info.set("Não achei nomes nem números na lista. Cole a mensagem da AOE (um nome por linha) ou os números de chamada.".into());
            return;
        }
        let turma: Vec<(String, String)> = lista.with_untracked(|l| {
            l.as_ref().map(|v| v.iter().filter(|x| !x.dispensado).map(|x| (x.numero.clone(), x.nome.clone())).collect()).unwrap_or_default()
        });
        let (achados, nao) = casar_lista(&turma, &nomes, &numeros);
        let marca = lista_de.get_untracked();
        let outra = if marca == 'F' { 'C' } else { 'F' };
        marcas.update(|m| {
            for (n, _) in &turma {
                m.insert(n.clone(), if achados.contains(n) { marca } else { outra });
            }
        });
        let quem = if marca == 'F' { "faltaram" } else { "vieram" };
        info.set(if nao.is_empty() {
            format!("Pronto: {} {quem}, conforme a lista. Confira e salve.", achados.len())
        } else {
            format!(
                "{} {quem}, conforme a lista. Não achei na turma: {}. Marque essas pessoas à mão antes de salvar.",
                achados.len(),
                nao.join(", ")
            )
        });
        colar_aberto.set(false);
        mexeu();
    };

    let marcar = move |numero: String, c: char| {
        marcas.update(|m| {
            if m.get(&numero) == Some(&c) {
                m.remove(&numero);
            } else {
                m.insert(numero, c);
            }
        });
        mexeu();
    };
    // "Marcar os demais como: C" só preenche quem está SEM marca; nunca troca uma F já posta
    let demais_c = move |_: leptos::ev::MouseEvent| {
        let ativos: Vec<String> = lista.with_untracked(|l| {
            l.as_ref().map(|v| v.iter().filter(|x| !x.dispensado).map(|x| x.numero.clone()).collect()).unwrap_or_default()
        });
        marcas.update(|m| {
            for n in ativos {
                m.entry(n).or_insert('C');
            }
        });
        mexeu();
    };
    let contagem = move || {
        let ativos: Vec<String> = lista.with(|l| l.as_ref().map(|v| v.iter().filter(|x| !x.dispensado).map(|x| x.numero.clone()).collect()).unwrap_or_default());
        let m = marcas.get();
        let c = ativos.iter().filter(|n| m.get(*n) == Some(&'C')).count();
        let f = ativos.iter().filter(|n| m.get(*n) == Some(&'F')).count();
        (ativos.len(), c, f)
    };

    // o registro editado aqui vai pelo mesmo "Enviar" da aula (a prévia e o Sim aparecem no cartão da aula)
    let enviar = move |ops: Vec<Operacao>, rotulo: &'static str| {
        lancador.preparar.run((ops, rotulo.to_owned(), format!("painel:{}", chave_dia(&data.get_value(), &a.get_value()))));
    };

    let salvar_chamada = move |_: leptos::ev::MouseEvent| {
        let m = marcas.get_untracked();
        let ativos: Vec<String> = lista.with_untracked(|l| l.as_ref().map(|v| v.iter().filter(|x| !x.dispensado).map(|x| x.numero.clone()).collect()).unwrap_or_default());
        if ativos.is_empty() || ativos.iter().any(|n| !m.contains_key(n)) {
            return;
        }
        let presencas: Vec<String> = ativos.iter().filter(|n| m.get(*n) == Some(&'C')).cloned().collect();
        let faltas: Vec<String> = ativos.iter().filter(|n| m.get(*n) == Some(&'F')).cloned().collect();
        // 28/11/2026: a chamada fica GUARDADA (nada vai ao Diário ainda) e vira requisito verde; vai no "Enviar" da aula,
        // no do dia ou no do cartão das chamadas que faltam, com a prévia e o Sim
        let mut aulas = vec![a.get_value()];
        if !so_esta.get_untracked() {
            aulas.extend(irmas.get_value());
        }
        let n = aulas.len();
        chamadas_prontas.update(|mapa| {
            for x in &aulas {
                mapa.insert(
                    chave_dia(&data.get_value(), x),
                    vec![Operacao::Chamada { data: data.get_value(), aula: ponta(x), presencas: presencas.clone(), faltas: faltas.clone() }],
                );
            }
        });
        // 28/11/2026 (Rafael: "o botão de enviar já deve ser o sim"): o mesmo toque envia a chamada de TODAS as aulas
        // da turma no dia (o ensaio confere e grava; surpresa para e pergunta). A chamada continua guardada (cifrada)
        // até gravar.
        let ops: Vec<Operacao> = aulas
            .iter()
            .map(|x| Operacao::Chamada { data: data.get_value(), aula: ponta(x), presencas: presencas.clone(), faltas: faltas.clone() })
            .collect();
        info.set(format!(
            "✅ Chamada ({} presenças, {} faltas) indo para {n} aula(s): conferindo no Diário e gravando. Acompanhe na bolinha de progresso.",
            presencas.len(),
            faltas.len()
        ));
        lista.set(None);
        lancador.preparar.run((ops, "Enviar a chamada ao Diário".to_owned(), format!("auto:painel:{}", chave_dia(&data.get_value(), &a.get_value()))));
    };

    let abrir_registro = move |_: leptos::ev::MouseEvent| {
        #[derive(Serialize)]
        struct Args {
            alvo: Alvo,
            data: String,
            horario: String,
        }
        if lendo.get_untracked() {
            return;
        }
        let p = ponta(&a.get_value());
        lendo.set(true);
        reg_info.set("Lendo esta aula no Diário (sem gravar nada)...".into());
        spawn_local(async move {
            match chamar::<SituacaoT>("diario_situacao", Args { alvo: p.alvo, data: data.get_value(), horario: p.horario }).await {
                Ok(s) => {
                    let freq = match &s.frequencia {
                        Some(f) if f.tem_chamada => format!("Chamada salva ({} presenças de {}, {}).", f.presencas, f.alunos, f.ultima_alteracao),
                        Some(_) => "Chamada: ainda não salva.".to_owned(),
                        None => String::new(),
                    };
                    if s.registro.is_none() {
                        reg.set(None);
                        reg_info.set(format!("Não consegui ler o registro desta aula ({}). Toque em Abrir o registro salvo no Diário de novo.", s.avisos.join("; ")));
                        lendo.set(false);
                        return;
                    }
                    reg_existia.set(s.registro.as_ref().is_some_and(|r| r.ja_tem_registro && !r.texto.trim().is_empty()));
                    let (texto, rinfo) = match &s.registro {
                        Some(r) if r.ja_tem_registro && !r.texto.trim().is_empty() => (
                            r.texto.clone(),
                            format!("Registro salvo no Diário{}: edite se precisar e salve.", if r.ultima_alteracao.is_empty() { String::new() } else { format!(" ({})", r.ultima_alteracao) }),
                        ),
                        _ => {
                            let sugestao = plano
                                .get_value()
                                .and_then(|p| texto_registro(&a.get_value(), &p, &data.get_value(), &[]).ok())
                                .unwrap_or_default();
                            (sugestao, "Sem registro salvo neste horário: abaixo, a sugestão do escopo (edite se quiser).".to_owned())
                        }
                    };
                    let avisos = if s.avisos.is_empty() { String::new() } else { format!(" ({})", s.avisos.join("; ")) };
                    reg_info.set(format!("{freq} {rinfo}{avisos}"));
                    // revisão 28/11: abrir o registro SALVO não conta como ler o texto que o Enviar manda
                    reg.set(Some(texto));
                }
                Err(e) => reg_info.set(e),
            }
            lendo.set(false);
        });
    };
    let salvar_registro = move |_: leptos::ev::MouseEvent| {
        let Some(texto) = reg.get_untracked() else { return };
        if texto.trim().chars().count() < 20 {
            reg_info.set("O texto do registro precisa de pelo menos 20 letras.".into());
            return;
        }
        // material (Tarefa SP) só quando não havia registro salvo e o plano marcou: editar não reenvia tarefa
        let material = if !reg_existia.get_untracked() {
            plano.get_value().map(|p| material_de(&a.get_value(), &p, &data.get_value())).unwrap_or_default()
        } else {
            String::new()
        };
        let op = Operacao::Registro { data: data.get_value(), aula: ponta(&a.get_value()), texto, material, forcar: true };
        enviar(vec![op], "Registro no Diário");
    };

    view! {
        <div class="painel-aula">
            <div class="chips">
                <button class=move || classe_req("botao", chamada_req.and_then(|s| s.get())) disabled=move || lendo.get() on:click=abrir_chamada>
                    {move || {
                        let icone = match chamada_req.and_then(|s| s.get()) { Some(true) => "✅ ", Some(false) => "⛔ ", None => "" };
                        format!("{icone}{}", if lista.with(Option::is_some) { "Ler a chamada de novo" } else { "Fazer a chamada aqui" })
                    }}
                </button>
                <button class="botao" disabled=move || lendo.get() on:click=abrir_registro>
                    {move || if reg.with(Option::is_some) { "Ler o registro de novo" } else { "Abrir o registro salvo no Diário" }}
                </button>
            </div>
            {move || (!info.get().is_empty()).then(|| view! { <p class="meta">{info.get()}</p> })}
            {move || (editor_aberto.get()).then(|| foto.get().map(|u| {
                let turma: Vec<(String, String)> = lista.with_untracked(|l| {
                    l.as_ref().map(|v| v.iter().filter(|x| !x.dispensado).map(|x| (x.numero.clone(), x.nome.clone())).collect()).unwrap_or_default()
                });
                view! {
                    <crate::foto_chamada::EditorFoto url=u turma=turma ao_aplicar=aplicar_foto
                        fechar=Callback::new(move |_: ()| editor_aberto.set(false))/>
                }
            })).flatten()}
            {move || lista.get().map(|v| {
                let (_, c, f) = contagem();
                view! {
                    <div class="chamada">
                        <div class="modo-chamada">
                            <p class="explica">"Tem a foto do caderno ou a lista da AOE? Use aqui; ou marque direto na lista abaixo."</p>
                            <div class="modos">
                                <label class="botao grande">
                                    "📷 Foto do caderno"<small>"a que a AOE mandou: marco olhando"</small>
                                    <input type="file" accept="image/*" class="oculto" on:change=escolher_foto/>
                                </label>
                                <button class="botao grande" disabled=move || ocupado.get() on:click=move |_| colar_aberto.update(|a| *a = !*a)>
                                    "📝 Colar a lista da AOE"<small>"nomes ou números do WhatsApp"</small>
                                </button>
                            </div>
                            <Show when=move || colar_aberto.get()>
                                <div class="colar-lista">
                                    <div class="chips">
                                        <span class="meta">"A lista é de quem:"</span>
                                        <button class="chip" class:sel=move || lista_de.get() == 'F' on:click=move |_| lista_de.set('F')>"FALTOU"</button>
                                        <button class="chip" class:sel=move || lista_de.get() == 'C' on:click=move |_| lista_de.set('C')>"VEIO"</button>
                                    </div>
                                    <textarea rows="5" placeholder="Cole aqui a mensagem (um nome por linha, ou os números de chamada)"
                                        prop:value=move || lista_colada.get() on:input=move |ev| lista_colada.set(event_target_value(&ev))></textarea>
                                    <button class="botao primario" on:click=aplicar_lista>"Marcar pela lista"</button>
                                    <p class="meta">"A lista fica só nesta tela: não é guardada nem enviada."</p>
                                </div>
                            </Show>
                            {move || foto.get().map(|u| view! {
                                <figure class="foto-caderno" class:grande=move || foto_grande.get()>
                                    <img src=u alt="Foto do caderno de chamada (só neste aparelho)" on:click=move |_| foto_grande.update(|g| *g = !*g)/>
                                    <figcaption class="chips">
                                        <span class="meta">"Toque na foto para aumentar. Ela não é guardada nem enviada."</span>
                                        <button class="botao primario" on:click=move |_| editor_aberto.set(true)>"✏️ Marcar a foto e ler a chamada"</button>
                                        <button class="chip" on:click=move |_| soltar_foto()>"Tirar a foto"</button>
                                    </figcaption>
                                </figure>
                            })}
                        </div>
                        <div class="marcar-rapido">
                            <button class="botao" disabled=move || ocupado.get() on:click=move |_| todos('C')>"✋ Vieram quase todos"<small>"todos C; toque no F de quem faltou"</small></button>
                            <button class="botao" disabled=move || ocupado.get() on:click=move |_| todos('F')>"🙋 Vieram poucos"<small>"todos F; toque no C de quem veio"</small></button>
                        </div>
                        <div class="chips">
                            <button class="chip" disabled=move || ocupado.get() on:click=demais_c>"Marcar os demais como: C"</button>
                            <span class="meta">{format!("{c} C · {f} F")}</span>
                        </div>
                        <ul class="alunos">
                            {v.into_iter().map(|x| {
                                let n = x.numero.clone();
                                let (n1, n2, n3, n4, n5, n6) = (n.clone(), n.clone(), n.clone(), n.clone(), n.clone(), n.clone());
                                if x.dispensado {
                                    view! { <li class="aluno dispensado"><span class="mono num">{n}</span><span class="nome">{x.nome}</span><span class="meta">"dispensado"</span></li> }.into_any()
                                } else {
                                    view! {
                                        <li class="aluno" class:falta=move || marcas.with(|m| m.get(&n1) == Some(&'F')) class:sem-marca=move || marcas.with(|m| !m.contains_key(&n2))>
                                            <span class="mono num">{n}</span>
                                            <span class="nome">{x.nome}</span>
                                            <button class="cf c" disabled=move || ocupado.get() class:sel=move || marcas.with(|m| m.get(&n3) == Some(&'C')) on:click=move |_| marcar(n5.clone(), 'C')>"C"</button>
                                            <button class="cf f" disabled=move || ocupado.get() class:sel=move || marcas.with(|m| m.get(&n4) == Some(&'F')) on:click=move |_| marcar(n6.clone(), 'F')>"F"</button>
                                        </li>
                                    }.into_any()
                                }
                            }).collect::<Vec<_>>()}
                        </ul>
                        {(!irmas.with_value(Vec::is_empty)).then(|| view! {
                            <div class="chips">
                                <span class="meta">{format!("Vale também para: {}", irmas.with_value(|v| v.iter().map(|o| format!("{} {}", o.inicio, disc_curta(&o.disciplina))).collect::<Vec<_>>().join(", ")))}</span>
                                <button class="chip" class:sel=move || so_esta.get() disabled=move || ocupado.get()
                                    on:click=move |_| { so_esta.update(|x| *x = !*x); mexeu(); }>"só esta aula"</button>
                            </div>
                        })}
                        <button class="botao primario largo"
                            disabled=move || { let (t, c, f) = contagem(); t > c + f || ocupado.get() }
                            on:click=salvar_chamada>
                            {move || {
                                let (total, c, f) = contagem();
                                let faltam = total.saturating_sub(c + f);
                                let n = if so_esta.get() { 1 } else { 1 + irmas.with_value(Vec::len) };
                                if faltam > 0 { format!("Faltam {faltam} sem marca") } else { format!("✅ Sim, enviar a chamada ao Diário ({c} presenças, {f} faltas) para {n} aula(s)") }
                            }}
                        </button>
                    </div>
                }
            })}
            {move || (!reg_info.get().is_empty()).then(|| view! { <p class="meta">{reg_info.get()}</p> })}
            {move || reg.get().map(|t| view! {
                <div class="registro-aula">
                    <textarea class="registro" rows="10" prop:value=t prop:disabled=move || ocupado.get() on:input=move |ev| { reg.set(Some(event_target_value(&ev))); mexeu(); }></textarea>
                    <button class="botao primario largo" disabled=move || ocupado.get() on:click=salvar_registro>"Salvar registro"</button>
                </div>
            })}
            // a prévia do registro editado aqui aparece AQUI (aula verde ou cartão de chamadas não têm o Enviar da aula)
            <PreviaSim escopo=format!("painel:{}", chave_dia(&data.get_value(), &a.get_value()))/>
            // a chamada enviada daqui: a prévia só aparece se o Diário mostrou algo diferente
            <PreviaSim escopo=format!("auto:painel:{}", chave_dia(&data.get_value(), &a.get_value()))/>
        </div>
    }
}

/// O "conferir" e o "Sim" do Diário, para a aula, o dia e as turmas (os botões ficam junto do que lançam).
#[derive(Clone, Copy)]
struct Lancador {
    preparar: Callback<(Vec<Operacao>, String, String)>,
    confirmar: Callback<()>,
}

/// Requisitos (vermelho/verde), o botão "Enviar" e, depois de conferir, a prévia com o "✅ Sim, gravar no Diário"
/// no mesmo lugar (28/11/2026).
#[component]
fn BotaoLancar(escopo: String, rotulo: String, reqs: Vec<(bool, String)>, ops: Vec<Operacao>) -> impl IntoView {
    let EstadoDiario { preparo, escopo_preparo, ocupado, .. } = expect_context::<EstadoDiario>();
    let lancador = expect_context::<Lancador>();
    let n_ops = ops.len();
    let liberado = reqs.iter().all(|r| r.0) && n_ops > 0 && n_ops <= MAX_LOTE;
    let motivo = if reqs.iter().any(|r| !r.0) {
        "Complete os itens em vermelho para liberar."
    } else if n_ops == 0 {
        "Nada a enviar: está tudo no Diário."
    } else if n_ops > MAX_LOTE {
        "São mais de 16 lançamentos de uma vez: envie aula por aula."
    } else {
        ""
    };
    let ops = StoredValue::new(ops);
    let (esc, rot) = (StoredValue::new(format!("auto:{escopo}")), StoredValue::new(rotulo.clone()));
    view! {
        <div class="lancar">
            <ul class="requisitos">
                {reqs.into_iter().map(|(ok, t)| view! {
                    <li class=if ok { "ok" } else { "falta" }>{if ok { "✅ " } else { "⛔ " }}{t}</li>
                }).collect::<Vec<_>>()}
            </ul>
            {move || {
                let minha = escopo_preparo.get() == esc.get_value() && preparo.with(Option::is_some);
                if minha {
                    view! { <PreviaSim escopo=esc.get_value()/> }.into_any()
                } else {
                    view! {
                        <button class="botao primario largo sim" disabled=move || !liberado || ocupado.get()
                            on:click=move |_| lancador.preparar.run((ops.get_value(), rot.get_value(), esc.get_value()))>
                            {rot.get_value()}
                        </button>
                        {liberado.then(|| view! { <p class="meta">"Tocar é o seu SIM: o Ordoc confere no Diário e grava. Se encontrar algo diferente, para e pergunta."</p> })}
                        {(!motivo.is_empty()).then(|| view! { <p class=if liberado { "meta" } else { "falta-texto" }>{motivo}</p> })}
                    }.into_any()
                }
            }}
        </div>
    }
}

/// A prévia do ensaio e o "✅ Sim, gravar no Diário", no lugar do botão que pediu (escopo). Mostra em vermelho a
/// chamada que NÃO vai (ninguém fez a chamada da turma no dia), para o professor não achar que foi.
#[component]
fn PreviaSim(escopo: String) -> impl IntoView {
    let EstadoDiario { preparo, escopo_preparo, ocupado, .. } = expect_context::<EstadoDiario>();
    let lancador = expect_context::<Lancador>();
    move || {
        if escopo_preparo.get() != escopo {
            return ().into_any();
        }
        let Some(p) = preparo.get() else { return ().into_any() };
        let (sem, outros): (Vec<String>, Vec<String>) = p.pulados.iter().cloned().partition(|x| x.contains("Chamadas que faltam"));
        let n_sem = sem.len();
        // 28/11/2026 (Rafael: "carrega no Ordoc mas não sobe na SED"): com o celular deitado o Sim ficava abaixo da
        // dobra e parecia que estava feito. A tela rola sozinha até o Sim e avisa em cima que falta ele.
        if !p.chave.is_empty() {
            set_timeout(
                || {
                    if let Some(b) = document().query_selector(".previa .botao.primario.grande").ok().flatten() {
                        b.scroll_into_view_with_bool(false);
                    }
                },
                std::time::Duration::from_millis(200),
            );
        }
        view! {
            <div class="previa">
                {(!p.chave.is_empty()).then(|| view! {
                    <p class="falta-sim">"👇 Conferido no Diário, mas AINDA NÃO GRAVADO: falta o seu SIM no botão verde abaixo."</p>
                })}
                <p><b>{if p.chave.is_empty() { "Nada a gravar: já estava tudo no Diário.".to_owned() } else { p.pergunta.clone() }}</b></p>
                <ul>{p.itens.iter().cloned().map(|i| view! { <li><b>{i.rotulo}</b>": "{i.ficaria}</li> }).collect::<Vec<_>>()}</ul>
                {(n_sem > 0).then(|| view! {
                    <p class="falta-texto">{format!("⚠ {n_sem} chamada(s) NÃO vão: ninguém fez a chamada da turma no dia. Faça em \"Fazer a chamada aqui\".")}</p>
                    <ul class="falta-texto">{sem.into_iter().map(|x| view! { <li>{x.split(": ").next().unwrap_or_default().to_owned()}</li> }).collect::<Vec<_>>()}</ul>
                })}
                {(!outros.is_empty()).then(|| view! {
                    <p class="meta">"Fica de fora (motivo):"</p>
                    <ul class="meta">{outros.into_iter().map(|x| view! { <li>{x}</li> }).collect::<Vec<_>>()}</ul>
                })}
                <div class="chips">
                    {(!p.chave.is_empty()).then(|| view! {
                        <button class="botao primario grande" disabled=move || ocupado.get() on:click=move |_| lancador.confirmar.run(())>
                            {if n_sem > 0 { "✅ Sim, gravar só o que está na lista" } else { "✅ Sim, gravar no Diário" }}
                        </button>
                    })}
                    <button class="botao" disabled=move || ocupado.get() on:click=move |_| preparo.set(None)>{if p.chave.is_empty() { "Fechar" } else { "Cancelar" }}</button>
                </div>
            </div>
        }
        .into_any()
    }
}

/// Lançamentos por "sim" (o mesmo teto do back, `MAX_ITENS` em src-tauri/src/diario.rs).
const MAX_LOTE: usize = 16;

/// Começo do código do material da semana (Tarefa SP), se a aula marca a tarefa.
fn material_de(a: &AulaDiaVisao, p: &Plano, data: &str) -> String {
    if !p.tarefa {
        return String::new();
    }
    if !p.material_escolhido.is_empty() {
        return p.material_escolhido.clone();
    }
    escopo::componente_da_disciplina(&a.disciplina)
        .and_then(|c| escopo::prefixo_material(c, escopo::semana_estimada(data).0, p.semana))
        .unwrap_or_default()
}

/// "Pôr em dia" (pedido do Rafael em 20/11/2026: "não pode ficar aula para trás"): os lançamentos de UM dia inteiro
/// pelos planos iniciais (copiar a chamada de outra aula da turma e lançar o registro do escopo), sem aviso da escola
/// nem ocorrências. O ensaio do back ainda confere cada um no Diário e pula o que já está lá.
fn ops_do_dia(d: &DiaDoDiario, hoje: &str, agora: &str) -> Vec<Operacao> {
    let ps = planos_iniciais(d, hoje);
    let mut ops = Vec::new();
    for a in &d.aulas {
        let Some(p) = ps.get(&chave(a)) else { continue };
        if let Some(o) = d.aulas.iter().find(|o| !p.copiar_de.is_empty() && chave(o) == p.copiar_de) {
            ops.extend(copiar_da_turma(d, Some(o), a, p.por_cima, hoje, agora));
        }
        if p.registro && !registro_lancado(d, a) {
            if let Ok(texto) = texto_registro(a, p, &d.data, &[]) {
                // 28/11/2026 (revisão): nunca "por cima" no automático; registro já salvo vira pulado com o motivo
                ops.push(Operacao::Registro { data: d.data.clone(), aula: ponta(a), texto, material: material_de(a, p, &d.data), forcar: false });
            }
        }
    }
    ops
}

/// A cópia da chamada para `a`: procura em TODAS as outras aulas da turma no dia (a `preferida` primeiro, depois as
/// verdes e pela hora); o back lê cada uma no Diário e usa a que tem chamada salva.
fn copiar_da_turma(d: &DiaDoDiario, preferida: Option<&AulaDiaVisao>, a: &AulaDiaVisao, por_cima: bool, hoje: &str, agora: &str) -> Option<Operacao> {
    if !ja_comecou(a, &d.data, hoje, agora) {
        return None;
    }
    if por_cima && preferida.is_some() {
        return preferida
            .filter(|o| ja_comecou(o, &d.data, hoje, agora))
            .map(|o| Operacao::CopiarDaTurma { data: d.data.clone(), destino: ponta(a), candidatas: vec![ponta(o)], por_cima: true });
    }
    let mut candidatas: Vec<Ponta> = preferida.filter(|o| ja_comecou(o, &d.data, hoje, agora)).map(ponta).into_iter().collect();
    for o in origens_possiveis(&d.aulas, a)
        .into_iter()
        .filter(|o| preferida.is_none_or(|p| chave(o) != chave(p)) && ja_comecou(o, &d.data, hoje, agora))
        .take(7)
    {
        candidatas.push(ponta(o));
    }
    (!candidatas.is_empty()).then(|| Operacao::CopiarDaTurma { data: d.data.clone(), destino: ponta(a), candidatas, por_cima })
}



#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn leitura_pulada_pelo_back_e_reconhecida_e_erro_de_verdade_nao() {
        assert!(leitura_substituida("leitura trocada por outra mais nova (o professor mudou de dia)"));
        assert!(!leitura_substituida("a Sala do Futuro está sem login: entre (Sou Servidor, gov.br) e toque de novo"));
        assert!(!leitura_substituida(""));
    }

    // 29/11/2026: linhas FICTÍCIAS no formato que o back devolve no fim do "Sim"
    #[test]
    fn fim_do_sim_so_e_verde_com_todos_os_itens_ok() {
        let l = |s: &str| s.to_owned();
        let tudo = vec![l("OK: 07:00 2ª A (30 presenças de 30, conferido)"), l("OK: 07:50 2ª A (412 caracteres, conferido)")];
        assert_eq!(resumo_do_sim(&tudo, 2), (true, "2 de 2 gravados e conferidos no Diário".to_owned()));
        // um ERRO e o resto não lançado: antes saía verde com "3 item(ns) conferidos"
        let parou = vec![
            l("OK: 07:00 2ª A (30 presenças de 30, conferido)"),
            l("ERRO: 07:50 2ª A: não confirmado: confira no Diário"),
            l("1 item(ns) depois deste NÃO foram lançados: prepare de novo"),
        ];
        let (ok, msg) = resumo_do_sim(&parou, 3);
        assert!(!ok);
        assert!(msg.starts_with("1 de 3 gravados; 2 com erro"), "{msg}");
        // PULADO e a linha de resumo dos pulados não contam como gravados
        let pulado = vec![l("PULADO: 07:00 2ª A: mudou (nada gravado; prepare de novo)"), l("1 item(ns) pulados porque o Diário mudou")];
        assert!(!resumo_do_sim(&pulado, 1).0);
        // "OK" no meio da linha não conta; lista vazia não é sucesso
        assert!(!resumo_do_sim(&[l("ERRO: aula OK: falhou")], 1).0);
        assert_eq!(resumo_do_sim(&[], 0), (false, "nada foi gravado".to_owned()));
    }

    fn aula(inicio: &str, turma: &str, disc: &str, cor: &str) -> AulaDiaVisao {
        AulaDiaVisao { inicio: inicio.into(), fim: String::new(), escola: "Escola Exemplo".into(), turma: turma.into(), disciplina: disc.into(), cor: cor.into() }
    }

    #[test]
    fn plano_copia_da_verde_e_monta_o_registro() {
        let d = DiaDoDiario {
            data: "2026-11-18".into(),
            aulas: vec![
                aula("07:00", "2ª SÉRIE C", "REDES DE COMPUTADORES", "verde"),
                aula("07:50", "2ª SÉRIE C", "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "branco"),
                aula("11:30", "2ª SÉRIE C", "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "amarelo"),
            ],
            ..Default::default()
        };
        let p = planos_iniciais(&d, "2026-11-18");
        assert_eq!(p.len(), 2, "a verde não ganha ação");
        let segunda = &p[&chave(&d.aulas[2])];
        assert_eq!(segunda.copiar_de, chave(&d.aulas[0]));
        assert_eq!((segunda.semana, segunda.aula), (24, 2));
        let t = texto_registro(&d.aulas[1], &p[&chave(&d.aulas[1])], &d.data, &[]).unwrap();
        assert!(t.starts_with("Aula 1 (Semana 24)"), "{t}");
        // fora do prazo: nada
        assert!(planos_iniciais(&d, "2026-11-30").is_empty());
    }

    #[test]
    fn sem_verde_copia_da_primeira_aula_da_turma_de_outra_disciplina() {
        // Professor Presente atrasado: tudo branco, mas a chamada foi feita na primeira aula
        let d = DiaDoDiario {
            data: "2026-11-19".into(),
            aulas: vec![
                aula("12:55", "2ª SÉRIE A", "REDES DE COMPUTADORES", "branco"),
                aula("13:45", "2ª SÉRIE A", "METODOLOGIAS ÁGEIS", "branco"),
                aula("07:00", "3ª SÉRIE B", "BANCO DE DADOS", "branco"),
            ],
            ..Default::default()
        };
        let p = planos_iniciais(&d, "2026-11-19");
        assert_eq!(p[&chave(&d.aulas[0])].copiar_de, chave(&d.aulas[1]), "a primeira também procura nas outras da turma");
        assert_eq!(p[&chave(&d.aulas[1])].copiar_de, chave(&d.aulas[0]), "outra disciplina da mesma turma");
        assert!(p[&chave(&d.aulas[2])].copiar_de.is_empty(), "nunca de outra turma");
        assert!(!p[&chave(&d.aulas[1])].por_cima, "por cima só se o professor pedir");
        let o = origens_possiveis(&d.aulas, &d.aulas[0]);
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].inicio, "13:45");
    }

    #[test]
    fn aula_branca_com_registro_lancado_repete_por_cima_a_chamada_da_verde() {
        // terça 24/11 (só horários): 3 verdes e a 15:40 branca com o registro já lançado pelo Ordoc
        let d = DiaDoDiario {
            data: "2026-11-24".into(),
            aulas: vec![
                aula("12:55", "2ª SÉRIE A", "REDES DE COMPUTADORES E SEGURANÇA DA INFORMAÇÃO NA NÚVEM", "verde"),
                aula("14:50", "2ª SÉRIE A", "PROCESSOS DE DESENVOLVIMENTO DE SOFTWARE E METODOLOGIAS ÁGEIS", "verde"),
                aula("15:40", "2ª SÉRIE A", "PROCESSOS DE DESENVOLVIMENTO DE SOFTWARE E METODOLOGIAS ÁGEIS", "branco"),
            ],
            registros_feitos: vec![format!("{}|15:40", escopo::turma_curta("2ª SÉRIE A"))],
            ..Default::default()
        };
        let p = planos_iniciais(&d, "2026-11-24");
        let p40 = &p[&chave(&d.aulas[2])];
        assert!(p40.por_cima, "a chamada não está salva: vai por cima");
        assert_eq!(p40.copiar_de, chave(&d.aulas[0]), "origem verde (chamada salva de verdade)");
        let ops = ops_do_dia(&d, "2026-11-24", "20:00");
        assert_eq!(ops.len(), 1, "só a chamada: o registro já foi lançado");
        assert!(matches!(&ops[0], Operacao::CopiarDaTurma { por_cima: true, candidatas, .. } if candidatas.len() == 1));
        // sem registro lançado: nada de por cima (branco também é "chamada sem registro")
        let d2 = DiaDoDiario { registros_feitos: Vec::new(), ..d };
        assert!(!planos_iniciais(&d2, "2026-11-24")[&chave(&d2.aulas[2])].por_cima);
    }

    #[test]
    fn tarefa_sp_vem_do_que_o_diario_mostrou() {
        let mut d = DiaDoDiario {
            data: "2026-11-24".into(),
            aulas: vec![
                aula("12:55", "2ª SÉRIE A", "REDES DE COMPUTADORES E SEGURANÇA DA INFORMAÇÃO NA NÚVEM", "branco"),
                aula("14:50", "2ª SÉRIE A", "PROCESSOS DE DESENVOLVIMENTO DE SOFTWARE E METODOLOGIAS ÁGEIS", "branco"),
                aula("07:50", "2ª SÉRIE C", "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "branco"),
            ],
            ..Default::default()
        };
        // rótulos fictícios no formato do Diário
        d.materiais.insert(
            format!("{}|REDES DE COMPUTADORES E SEGURANÇA DA INFORMAÇÃO NA NÚVEM", escopo::turma_curta("2ª SÉRIE A")),
            MaterialT { data: "2026-11-20".into(), secao: true, opcoes: vec![OpcaoMaterialT { txt: "Aula 1 - EXEMPLO Tarefa Disponível".into(), tarefa: true }] },
        );
        d.materiais.insert(
            format!("{}|PROCESSOS DE DESENVOLVIMENTO DE SOFTWARE E METODOLOGIAS ÁGEIS", escopo::turma_curta("2ª SÉRIE A")),
            MaterialT { data: "2026-11-20".into(), secao: true, opcoes: vec![OpcaoMaterialT { txt: "Aula 1 - EXEMPLO".into(), tarefa: false }] },
        );
        let p = planos_iniciais(&d, "2026-11-24");
        let redes = &p[&chave(&d.aulas[0])];
        assert!(redes.tarefa);
        assert_eq!(material_de(&d.aulas[0], redes, &d.data), "Aula 1 - EXEMPLO Tarefa Disponível", "a escolhida vai ao Diário");
        assert!(!p[&chave(&d.aulas[1])].tarefa, "material sem tarefa disponível: não marca");
        assert!(p[&chave(&d.aulas[2])].tarefa, "ainda não vista: marcada, o ensaio confere");
    }

    #[test]
    fn todos_presentes_sem_prova_e_falta_virando_presenca_param_no_sim() {
        // formato real do ensaio (sem dado de aluno): o back marca com SUBSTITUI o que precisa do Sim do professor
        let p = |ficaria: &str, pulado: &str| -> Preparo {
            serde_json::from_value(serde_json::json!({
                "chave": "k", "pergunta": "Lançar?",
                "itens": [{ "rotulo": "Chamada 2ª C 26/11 às 09:30", "ficaria": ficaria }],
                "pulados": if pulado.is_empty() { vec![] } else { vec![pulado] }
            }))
            .unwrap()
        };
        assert!(sem_surpresa(&p("20 presenças de 29 (faltas nº 2, 6)", "")));
        assert!(!sem_surpresa(&p("SUBSTITUI o «todos presentes» que o Diário mostra nesta aula (sem prova de que foi salva) pelas 9 falta(s) da aula das 08:40; 20 presenças de 29", "")));
        assert!(!sem_surpresa(&p("SUBSTITUI a chamada salva desta aula: 1 falta(s) viram presença; 29 presenças de 29", "")));
        // a aula com a chamada de faltas fica com a dela: não é surpresa
        assert!(sem_surpresa(&p("20 presenças de 29", "Chamada 08:40: já tem a chamada salva (9 falta(s)) e a de origem mostra todos presentes: fica a desta aula")));
        assert!(!sem_surpresa(&p("20 presenças de 29", "Chamada 08:40: já tem chamada (20 presenças de 29; a de origem tem 27): se a aula continua branca…")));
    }

    #[test]
    fn chamada_guardada_volta_igual_depois_de_reabrir_o_app() {
        let a = aula("12:55", "2ª SÉRIE A", "REDES DE COMPUTADORES", "branco");
        let mut m: HashMap<String, Vec<Operacao>> = HashMap::new();
        m.insert(
            chave_dia("2026-11-26", &a),
            vec![Operacao::Chamada { data: "2026-11-26".into(), aula: ponta(&a), presencas: vec!["1".into(), "2".into()], faltas: vec!["3".into()] }],
        );
        let json = serde_json::to_string(&m).expect("grava");
        let volta: HashMap<String, Vec<Operacao>> = serde_json::from_str(&json).expect("lê");
        assert_eq!(format!("{volta:?}"), format!("{m:?}"));
        assert!(json.contains("\"tipo\":\"chamada\""), "só números, data, turma e horário");
    }

    #[test]
    fn por_cima_usa_so_a_chamada_que_o_professor_escolheu() {
        // terça 24/11 (caso real, só horários): a das 15:40 parecia feita (todos presentes) e ficava branca
        let d = DiaDoDiario {
            data: "2026-11-24".into(),
            aulas: vec![
                aula("12:55", "2ª SÉRIE A", "REDES DE COMPUTADORES", "verde"),
                aula("13:45", "2ª SÉRIE A", "REDES DE COMPUTADORES", "verde"),
                aula("15:40", "2ª SÉRIE A", "METODOLOGIAS ÁGEIS", "branco"),
            ],
            ..Default::default()
        };
        let op = copiar_da_turma(&d, Some(&d.aulas[1]), &d.aulas[2], true, "2026-11-28", "08:00").expect("aula já começou");
        let Operacao::CopiarDaTurma { candidatas, por_cima, .. } = op else { panic!("era cópia") };
        assert!(por_cima);
        assert_eq!(candidatas.iter().map(|c| c.horario.as_str()).collect::<Vec<_>>(), vec!["13:45"], "nunca cai em outra aula");
        // sem por cima continua procurando nas outras (o back pula a que já tem chamada)
        let Some(Operacao::CopiarDaTurma { candidatas, .. }) = copiar_da_turma(&d, Some(&d.aulas[1]), &d.aulas[2], false, "2026-11-28", "08:00") else {
            panic!("era cópia")
        };
        assert_eq!(candidatas.len(), 2);
    }

    #[test]
    fn registro_lido_continua_lido_ao_tirar_a_tarefa() {
        // 28/11 (Rafael): desmarcar a Tarefa mudava o texto e o botão ficava apagado sem dizer por quê
        let mut p = planos_iniciais(
            &DiaDoDiario { data: "2026-11-24".into(), aulas: vec![aula("12:55", "2ª SÉRIE A", "REDES DE COMPUTADORES", "branco")], ..Default::default() },
            "2026-11-24",
        )
        .into_values()
        .next()
        .expect("plano");
        let lido = assinatura_registro(&p);
        p.tarefa = !p.tarefa;
        p.incluir_ocorrencias = !p.incluir_ocorrencias;
        assert_eq!(assinatura_registro(&p), lido, "Tarefa e ocorrências não pedem reler");
        p.aula += 1;
        assert_ne!(assinatura_registro(&p), lido, "outra aula do escopo pede ler de novo");
    }

    #[test]
    fn por_em_dia_lanca_o_que_da_e_lista_o_que_precisa_da_chamada() {
        // dia fictício: a 2ª Z tem verde (copia dela); a 3ª Y só tem aulas brancas (a primeira precisa do professor)
        let d = DiaDoDiario {
            data: "2026-11-19".into(),
            aulas: vec![
                aula("07:00", "2ª SÉRIE Z", "REDES DE COMPUTADORES", "verde"),
                aula("07:50", "2ª SÉRIE Z", "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "branco"),
                aula("08:40", "3ª SÉRIE Y", "CARREIRA E COMPETENCIAS PARA O MERCADO DE TRABALHO", "branco"),
                aula("09:30", "3ª SÉRIE Y", "CARREIRA E COMPETENCIAS PARA O MERCADO DE TRABALHO", "branco"),
            ],
            ..Default::default()
        };
        let ops = ops_do_dia(&d, "2026-11-20", "23:59");
        let copias = ops.iter().filter(|o| matches!(o, Operacao::CopiarDaTurma { .. })).count();
        let registros = ops.iter().filter(|o| matches!(o, Operacao::Registro { .. })).count();
        assert_eq!(copias, 3, "2ª Z procura (a verde primeiro); as duas da 3ª Y procuram uma na outra (o back acha a salva)");
        let Some(Operacao::CopiarDaTurma { candidatas, .. }) = ops.iter().find(|o| matches!(o, Operacao::CopiarDaTurma { .. })) else { panic!() };
        assert_eq!(candidatas[0].horario, "07:00", "a verde primeiro");
        assert_eq!(registros, 3, "toda aula não verde ganha registro");
        assert!(grupos_para_chamada(std::slice::from_ref(&d), &[], "2026-11-20", "23:59").is_empty(), "toda turma com 2+ aulas procura a chamada sozinha");
        // o ensaio leu a 3ª Y sem chamada nenhuma: vira UM pedido com as duas aulas (a chamada vale para as duas)
        let sem = [SemChamadaT { data: "2026-11-19".into(), escola: "Escola Exemplo".into(), turma: "3ª SÉRIE Y".into() }];
        let g = grupos_para_chamada(std::slice::from_ref(&d), &sem, "2026-11-20", "23:59");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].aulas.iter().map(|a| a.inicio.as_str()).collect::<Vec<_>>(), vec!["08:40", "09:30"]);
        assert!(grupos_para_chamada(std::slice::from_ref(&d), &sem, "2026-11-30", "23:59").is_empty(), "fora do prazo: não pede");
        // fora do prazo de 5 dias: nada
        assert!(ops_do_dia(&d, "2026-11-30", "23:59").is_empty());
    }

    #[test]
    fn aula_de_eventual_e_amarela_sem_origem() {
        // vermelho = lançada por eventual: não é do professor, nunca entra no lote
        let d = DiaDoDiario {
            data: "2026-11-19".into(),
            aulas: vec![
                aula("07:00", "2ª SÉRIE Z", "REDES DE COMPUTADORES", "vermelho"),
                aula("08:40", "3ª SÉRIE Y", "CARREIRA E COMPETENCIAS PARA O MERCADO DE TRABALHO", "amarelo"),
            ],
            ..Default::default()
        };
        assert!(!planos_iniciais(&d, "2026-11-20").contains_key(&chave(&d.aulas[0])));
        assert!(ops_do_dia(&d, "2026-11-20", "23:59").iter().all(|o| !matches!(o, Operacao::CopiarDaTurma { .. })));
        let falta = grupos_para_chamada(std::slice::from_ref(&d), &[], "2026-11-20", "23:59");
        assert_eq!(falta.len(), 1, "amarela sem origem pede a chamada; a vermelha (eventual) nunca");
        assert!(falta[0].aulas[0].disciplina.contains("CARREIRA"));
    }

    #[test]
    fn campo_do_requisito_vermelho_ate_cumprir() {
        assert_eq!(classe_req("campo-req", Some(false)), "campo-req req-falta");
        assert_eq!(classe_req("campo-req", Some(true)), "campo-req req-ok");
        assert_eq!(classe_req("botao", None), "botao", "aula sem requisito fica sem cor");
    }

    #[test]
    fn marcacao_de_um_dia_nao_vale_para_outro() {
        // revisão 28/11: a mesma aula se repete toda semana; a chamada guardada e o "lido" são do DIA
        let a = aula("12:55", "2ª A", "Redes", "branco");
        assert_ne!(chave_dia("2026-11-24", &a), chave_dia("2026-12-01", &a));
        assert!(chave_dia("2026-11-24", &a).ends_with(&chave(&a)));
    }

    #[test]
    fn sessao_vencida_para_o_por_em_dia() {
        assert!(pede_login("é preciso entrar no portal: faça o login na página que o Ordoc abriu e toque em Atualizar de novo"));
        assert!(pede_login("não consegui entrar no Diário: toque em \"Entrar em todos os sistemas\""));
        assert!(!pede_login("o calendário da turma não abriu"));
    }

    #[test]
    fn lista_colada_da_aoe_casa_com_a_turma() {
        // turma e lista FICTÍCIAS, escritas do zero
        let turma: Vec<(String, String)> = [
            ("01", "ANA BEATRIZ SOUZA"), ("02", "BRUNO COSTA LIMA"), ("03", "MARIA APARECIDA DA SILVA"),
            ("04", "MARIA EDUARDA SILVA"), ("05", "JOÃO PEDRO ÁVILA"),
        ].iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
        let texto = "Faltaram na 2ª A hoje (27/11):\n1 - Ana Beatriz Souza\n• joao pedro avila\nMaria Silva\nCarlos Inventado Nunes";
        let (nomes, numeros) = ler_lista_colada(texto);
        assert!(numeros.is_empty());
        assert_eq!(nomes.len(), 4, "o cabeçalho com data fica de fora: {nomes:?}");
        let (achados, nao) = casar_lista(&turma, &nomes, &numeros);
        assert_eq!(achados, vec!["01".to_owned(), "05".to_owned()]);
        assert!(nao.contains(&"MARIA SILVA".to_owned()), "duas Marias Silva: não chuta");
        assert!(nao.contains(&"CARLOS INVENTADO NUNES".to_owned()));
        // só números de chamada
        let (nomes, numeros) = ler_lista_colada("3, 4\n12");
        assert!(nomes.is_empty());
        let (achados, nao) = casar_lista(&turma, &nomes, &numeros);
        assert_eq!(achados, vec!["03".to_owned(), "04".to_owned()]);
        assert_eq!(nao, vec!["nº 12".to_owned()]);
    }

    #[test]
    fn le_os_nomes_do_aviso_e_ignora_cabecalhos() {
        // aviso fictício no formato do que a escola manda
        let aviso = "Professores revisar a chamada das seguintes salas no dia 19/11/2026\n\n2A\nFULANA DE TAL\n  CICRANO  BELTRANO \nJOÃO D'ÁVILA\nFULANA DE TAL\no que faltaram\nMARIA";
        assert_eq!(nomes_do_aviso(aviso), vec!["FULANA DE TAL", "CICRANO BELTRANO", "JOÃO D'ÁVILA"]);
        assert!(nomes_do_aviso("2A\n19/11").is_empty());
    }

    #[test]
    fn so_repete_chamada_de_aula_que_ja_comecou() {
        let d = DiaDoDiario {
            data: "2026-11-20".into(),
            aulas: vec![
                aula("07:00", "2ª SÉRIE Z", "REDES DE COMPUTADORES", "verde"),
                aula("08:40", "2ª SÉRIE Z", "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "branco"),
                aula("10:20", "2ª SÉRIE Z", "LÓGICA E LINGUAGEM DE PROGRAMAÇÃO", "branco"),
            ],
            ..Default::default()
        };
        // 09:00: a das 08:40 repete da 07:00; a das 10:20 ainda não começou
        let Some(Operacao::CopiarDaTurma { candidatas, .. }) = copiar_da_turma(&d, None, &d.aulas[1], true, "2026-11-20", "09:00") else { panic!() };
        assert_eq!(candidatas.iter().map(|c| c.horario.as_str()).collect::<Vec<_>>(), vec!["07:00"]);
        assert!(copiar_da_turma(&d, None, &d.aulas[2], true, "2026-11-20", "09:00").is_none());
        // dia passado: todas valem
        assert!(copiar_da_turma(&d, None, &d.aulas[2], true, "2026-11-21", "06:00").is_some());
    }

    #[test]
    fn prazo_e_datas() {
        assert!(no_prazo("2026-11-18", "2026-11-18"));
        assert!(no_prazo("2026-11-14", "2026-11-18"));
        assert!(!no_prazo("2026-11-13", "2026-11-18"));
        assert!(!no_prazo("2026-11-19", "2026-11-18"));
        assert_eq!(data_extenso("2026-11-18"), "quarta, 18/11");
    }
}
