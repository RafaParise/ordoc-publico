//! Atalhos da IA por tela (pedido do Rafael, 27/11/2026: "a IA realizar ações referentes àquela tela ou aba"). A
//! barra de cima do Ordoc mostra os atalhos da tela aberta; cada um é uma frase que a IA do Ordoc já entende, e o teste
//! do `ordoc-ia` (`atalhos_de_toda_tela_caem_na_acao_certa`) confere que a frase cai na intenção anotada.
//!
//! Nenhum atalho grava nada sozinho: a IA mostra o que entendeu e o que vai fazer; escrita em portal passa pelo
//! `Confirmador` com o "sim" do professor (regra 7).

/// Um atalho: rótulo do botão, frase mandada à IA e a intenção esperada (id de `ordoc_ia::Intencao`). Com `acao`
/// (fase 2, 27/11/2026), o toque dispara direto a ação que a própria tela já tem (mesmo botão, mesma caixa do Sim),
/// sem passar pela conversa; a frase continua valendo para quem digita ou fala o pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Atalho {
    pub rotulo: &'static str,
    pub frase: &'static str,
    pub intencao: &'static str,
    pub acao: Option<&'static str>,
}

const fn a(rotulo: &'static str, frase: &'static str, intencao: &'static str) -> Atalho {
    Atalho { rotulo, frase, intencao, acao: None }
}

const fn ac(rotulo: &'static str, frase: &'static str, intencao: &'static str, acao: &'static str) -> Atalho {
    Atalho { rotulo, frase, intencao, acao: Some(acao) }
}

/// Ações de tela que a interface sabe disparar (cada tela escuta as suas). Ação nova: entra aqui e na tela.
pub const ACOES: [&str; 2] = ["diario.por_em_dia", "diario.ler"];

const HOJE: &[Atalho] = &[
    a("📊 O que falta para 100%", "o que falta para eu ficar 100%", "painel_situacao"),
    a("📅 Minhas aulas de hoje", "quais aulas eu tenho hoje", "aulas_do_dia"),
    a("📝 Aula branca no Presente", "minha aula ficou branca", "presenca_diagnosticar"),
];

const DIARIO: &[Atalho] = &[
    // Pôr em dia = repetir as chamadas já feitas e lançar os registros do escopo nos 5 dias do prazo, com um Sim só
    ac("✅ Pôr em dia: chamadas e registros", "replicar a chamada da primeira aula para as outras", "diario_pendencias", "diario.por_em_dia"),
    ac("↻ Ler o dia de novo na SED", "o que falta lançar no diário", "diario_pendencias", "diario.ler"),
    a("📋 O que falta lançar", "o que falta lançar no diário", "diario_pendencias"),
];

const SED: &[Atalho] = &[
    a("📝 Aula branca no Presente", "minha aula ficou branca", "presenca_diagnosticar"),
    a("📊 O que falta para 100%", "o que falta para eu ficar 100%", "painel_situacao"),
    a("📋 O que falta lançar", "o que falta lançar no diário", "diario_pendencias"),
];

const FREQUENCIA: &[Atalho] = &[
    a("⚠️ Quem está em risco por falta", "quais alunos estão em risco por falta", "frequencia_turmas"),
    a("📈 Porcentagem de faltas da turma", "porcentagem de faltas da turma", "frequencia_turmas"),
    a("🧾 Plano de recuperação", "faça o plano de recuperação do bimestre", "plano_recuperacao"),
];

const SALA_DO_FUTURO: &[Atalho] = &[
    a("📥 Entregas da EP", "ver as entregas da plataforma EP", "ep_entregas"),
    a("✅ Corrigir o Tarefa SP", "corrigir as tarefas do tarefa sp", "tarefasp_corrigir"),
    a("🧾 Plano de recuperação", "faça o plano de recuperação do bimestre", "plano_recuperacao"),
];

const EFAPE: &[Atalho] = &[
    a("🎓 O que falta na EFAPE", "o que falta na formação da efape", "efape_semanas"),
    a("🤝 Encontro do Multiplica", "quando é o encontro do multiplica", "multiplica_encontro"),
];

const FALA_SP: &[Atalho] = &[
    a("📨 Acompanhar protocolos", "acompanhar os meus protocolos", "protocolos_acompanhar"),
    a("⚖️ Responder protocolo", "responde o indeferimento do protocolo", "protocolo_responder"),
];

const PLANOS: &[Atalho] = &[
    a("🧾 Plano de recuperação", "faça o plano de recuperação do bimestre", "plano_recuperacao"),
    a("⏱️ Aula de última hora", "preciso de uma aula de última hora", "aula_eventual"),
];

const DOCS_ESCOLA: &[Atalho] = &[
    a("📄 O que falta na documentação", "o que falta na documentação da escola", "documentacao_conferir"),
    a("🧩 Versões do PEI", "qual versão adaptada eu entrego para o aluno com laudo", "pei_versoes"),
];

const CANVA: &[Atalho] = &[
    a("🎨 Cartaz no Canva", "faça um cartaz da feira de ciências no canva", "design_canva"),
    a("📊 Infográfico", "infográfico sobre o tema da aula no canva", "design_canva"),
];

const OPORTUNIDADES: &[Atalho] = &[a("🔎 Concursos e seleções abertos", "quais concursos estão abertos", "oportunidades_concursos")];

const SOU_SP: &[Atalho] = &[a("💰 Conferir contracheques", "conferir os contracheques no sou sp", "sousp_contracheques")];

/// Os atalhos da tela (`id` = o mesmo do `Tela::do_id` da interface). Tela sem atalho próprio usa os de Hoje.
pub fn da_tela(id: &str) -> &'static [Atalho] {
    match id {
        "diario" => DIARIO,
        "sed" => SED,
        "notas" => FREQUENCIA,
        "sala-do-futuro" | "corrigir" | "ep" => SALA_DO_FUTURO,
        "efape" => EFAPE,
        "pedidos" => FALA_SP,
        "planos" => PLANOS,
        "onedrive" => DOCS_ESCOLA,
        "canva" => CANVA,
        "oportunidades" => OPORTUNIDADES,
        "sousp" => SOU_SP,
        _ => HOJE,
    }
}

/// Todas as telas com atalho próprio (para o teste do `ordoc-ia`).
pub const TELAS: [&str; 12] =
    ["painel", "diario", "sed", "notas", "sala-do-futuro", "efape", "pedidos", "planos", "onedrive", "canva", "oportunidades", "sousp"];

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_tela_tem_atalhos_curtos() {
        for t in TELAS {
            let v = da_tela(t);
            assert!(!v.is_empty() && v.len() <= 3, "{t}");
            for x in v {
                assert!(x.rotulo.chars().count() <= 34, "{t}: rótulo longo {}", x.rotulo);
                assert!(!x.frase.is_empty() && !x.intencao.is_empty());
            }
        }
        assert_eq!(da_tela("tela-sem-atalho"), HOJE);
    }

    #[test]
    fn acoes_dos_atalhos_existem_e_vem_primeiro() {
        for t in TELAS {
            let v = da_tela(t);
            for x in v.iter().filter_map(|x| x.acao) {
                assert!(ACOES.contains(&x), "{t}: ação desconhecida {x}");
            }
            // ações da tela aparecem antes das perguntas à IA
            let primeira_pergunta = v.iter().position(|x| x.acao.is_none()).unwrap_or(v.len());
            assert!(v[primeira_pergunta..].iter().all(|x| x.acao.is_none()), "{t}");
        }
        assert_eq!(da_tela("diario")[0].acao, Some("diario.por_em_dia"));
    }
}
