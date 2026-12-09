//! Frequência lida no Diário de Classe (20/11/2026, tela "Notas e frequência"): cada vez que o app lê a chamada de
//! uma aula (prévia, conferência antes do "sim", situação, correção pelo aviso), guarda as faltas por NÚMERO da
//! chamada. Nada de nome nem RA: o número só identifica o aluno para quem está com a lista da turma no aparelho.
//! Nenhuma requisição a mais ao portal (regra 9): é o que o app já leu. A tela soma por turma e marca quem passa de
//! 20% de faltas (a regra do contrato).

use rusqlite::params;
use serde::Serialize;

use crate::error::{Result, StorageError};
use crate::BancoOrdoc;

/// Teto de alunos numa turma (a SED não passa disso; acima é leitura errada).
const MAX_ALUNOS: u32 = 120;

/// A chamada de UMA aula como o Diário mostrou. O `Debug` não lista os números (só a contagem).
#[derive(Clone, PartialEq, Eq)]
pub struct ChamadaLida {
    pub turma: String,
    pub disciplina: String,
    /// AAAA-MM-DD
    pub data: String,
    /// HH:MM
    pub horario: String,
    pub alunos: u32,
    /// Números da chamada que faltaram.
    pub faltas: Vec<u32>,
}

impl std::fmt::Debug for ChamadaLida {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChamadaLida")
            .field("data", &self.data)
            .field("horario", &self.horario)
            .field("alunos", &self.alunos)
            .field("faltas", &self.faltas.len())
            .finish_non_exhaustive()
    }
}

/// Faltas de um número da chamada na turma (nas aulas lidas).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FaltasDoNumero {
    pub numero: u32,
    pub faltas: u32,
    pub aulas: u32,
}

impl FaltasDoNumero {
    /// `faltas / aulas >= percentual / 100`, em inteiros (o limite exato dispara, como no núcleo).
    pub fn atingiu(&self, percentual: u32) -> bool {
        self.aulas > 0 && u64::from(self.faltas) * 100 >= u64::from(percentual) * u64::from(self.aulas)
    }
}

/// O que a tela mostra de uma turma num componente (no Ensino Médio a frequência é apurada por componente
/// curricular: Res. SE 62/2019, art. 5º).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FrequenciaDaTurma {
    pub turma: String,
    pub disciplina: String,
    /// Aulas com chamada lidas desse componente nessa turma.
    pub aulas: u32,
    pub primeira_data: String,
    pub ultima_data: String,
    /// Só quem tem ao menos uma falta, do que mais faltou para o que menos faltou.
    pub numeros: Vec<FaltasDoNumero>,
}

fn data_ok(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn horario_ok(h: &str) -> bool {
    let b = h.as_bytes();
    b.len() == 5 && b[2] == b':' && b[..2].iter().chain(&b[3..]).all(u8::is_ascii_digit)
}

impl ChamadaLida {
    fn conferir(&self) -> Result<()> {
        let ruim = |m: &'static str| Err(StorageError::ChamadaInvalida(m));
        if self.turma.trim().is_empty() || self.turma.len() > 120 || self.disciplina.len() > 160 {
            return ruim("turma ou disciplina fora do tamanho");
        }
        if !data_ok(&self.data) || !horario_ok(&self.horario) {
            return ruim("data (AAAA-MM-DD) ou horário (HH:MM) fora do formato");
        }
        if self.alunos == 0 || self.alunos > MAX_ALUNOS {
            return ruim("quantidade de alunos fora do limite");
        }
        let mut vistos = std::collections::BTreeSet::new();
        if self.faltas.iter().any(|n| *n == 0 || !vistos.insert(*n)) || self.faltas.len() > self.alunos as usize {
            return ruim("faltas com número zero, repetido ou mais faltas que alunos");
        }
        Ok(())
    }
}

impl BancoOrdoc {
    /// Guarda a chamada lida de uma aula; ler de novo a mesma aula troca pela leitura mais nova.
    pub fn gravar_chamada_lida(&self, c: &ChamadaLida) -> Result<()> {
        c.conferir()?;
        let mut faltas = c.faltas.clone();
        faltas.sort_unstable();
        self.conn
            .prepare_cached(
                "INSERT INTO frequencia_lida (turma, disciplina, data, horario, alunos, faltas, lido_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (turma, disciplina, data, horario) DO UPDATE SET
                     alunos = excluded.alunos, faltas = excluded.faltas, lido_em = excluded.lido_em",
            )?
            .execute(params![
                c.turma.trim(),
                c.disciplina.trim(),
                c.data,
                c.horario,
                c.alunos,
                serde_json::to_string(&faltas)?,
                self.agora()
            ])?;
        Ok(())
    }

    /// A frequência somada por turma e componente (em ordem de turma e componente), das chamadas lidas.
    pub fn frequencia_por_turma(&self) -> Result<Vec<FrequenciaDaTurma>> {
        let mut st = self.conn.prepare_cached(
            "SELECT turma, disciplina, data, faltas FROM frequencia_lida ORDER BY turma, disciplina, data, horario",
        )?;
        let linhas = st
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut turmas: Vec<FrequenciaDaTurma> = Vec::new();
        let mut contagem: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new();
        let fechar = |t: &mut FrequenciaDaTurma, c: &mut std::collections::BTreeMap<u32, u32>| {
            let mut numeros: Vec<FaltasDoNumero> =
                c.iter().map(|(n, f)| FaltasDoNumero { numero: *n, faltas: *f, aulas: t.aulas }).collect();
            numeros.sort_by(|a, b| b.faltas.cmp(&a.faltas).then(a.numero.cmp(&b.numero)));
            t.numeros = numeros;
            c.clear();
        };
        for (turma, disciplina, data, faltas) in linhas {
            if turmas.last().is_none_or(|t| t.turma != turma || t.disciplina != disciplina) {
                if let Some(t) = turmas.last_mut() {
                    fechar(t, &mut contagem);
                }
                turmas.push(FrequenciaDaTurma {
                    turma: turma.clone(),
                    disciplina,
                    aulas: 0,
                    primeira_data: data.clone(),
                    ultima_data: data.clone(),
                    numeros: Vec::new(),
                });
            }
            let Some(t) = turmas.last_mut() else { continue };
            t.aulas += 1;
            t.ultima_data = data;
            for n in serde_json::from_str::<Vec<u32>>(&faltas)? {
                *contagem.entry(n).or_insert(0) += 1;
            }
        }
        if let Some(t) = turmas.last_mut() {
            fechar(t, &mut contagem);
        }
        Ok(turmas)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::apoio::BancoTeste;

    fn chamada(turma: &str, disc: &str, data: &str, h: &str, faltas: &[u32]) -> ChamadaLida {
        ChamadaLida {
            turma: turma.into(),
            disciplina: disc.into(),
            data: data.into(),
            horario: h.into(),
            alunos: 30,
            faltas: faltas.to_vec(),
        }
    }

    #[test]
    fn soma_por_turma_e_componente_e_marca_o_limite_exato() {
        let t = BancoTeste::novo();
        let b = &t.banco;
        // turma fictícia "2ª SÉRIE Z": 2 aulas de Lógica e 3 de Redes (cada componente com a sua conta)
        b.gravar_chamada_lida(&chamada("2ª SÉRIE Z", "Lógica", "2026-11-17", "07:00", &[3, 7])).unwrap();
        b.gravar_chamada_lida(&chamada("2ª SÉRIE Z", "Lógica", "2026-11-17", "07:50", &[3])).unwrap();
        b.gravar_chamada_lida(&chamada("2ª SÉRIE Z", "Redes", "2026-11-18", "09:30", &[])).unwrap();
        b.gravar_chamada_lida(&chamada("2ª SÉRIE Z", "Redes", "2026-11-19", "09:30", &[12])).unwrap();
        b.gravar_chamada_lida(&chamada("2ª SÉRIE Z", "Redes", "2026-11-20", "09:30", &[3])).unwrap();
        b.gravar_chamada_lida(&chamada("3ª SÉRIE Y", "BD", "2026-11-19", "07:00", &[1])).unwrap();
        // ler de novo a mesma aula troca a leitura (corrigida no portal: o nº 12 estava presente)
        b.gravar_chamada_lida(&chamada("2ª SÉRIE Z", "Redes", "2026-11-19", "09:30", &[])).unwrap();
        let r = b.frequencia_por_turma().unwrap();
        assert_eq!(r.len(), 3);
        let (logica, redes) = (&r[0], &r[1]);
        assert_eq!(
            (logica.turma.as_str(), logica.disciplina.as_str(), logica.aulas, logica.primeira_data.as_str()),
            ("2ª SÉRIE Z", "Lógica", 2, "2026-11-17")
        );
        assert_eq!(logica.numeros, vec![
            FaltasDoNumero { numero: 3, faltas: 2, aulas: 2 },
            FaltasDoNumero { numero: 7, faltas: 1, aulas: 2 },
        ]);
        assert_eq!((redes.disciplina.as_str(), redes.aulas, redes.ultima_data.as_str()), ("Redes", 3, "2026-11-20"));
        assert_eq!(redes.numeros, vec![FaltasDoNumero { numero: 3, faltas: 1, aulas: 3 }], "o nº 12 foi corrigido");
        assert!(FaltasDoNumero { numero: 1, faltas: 1, aulas: 5 }.atingiu(20), "1 de 5 = 20% exatos dispara");
        assert!(!FaltasDoNumero { numero: 1, faltas: 1, aulas: 6 }.atingiu(20));
        assert_eq!((r[2].turma.as_str(), r[2].aulas), ("3ª SÉRIE Y", 1));
    }

    #[test]
    fn recusa_leitura_fora_do_formato_sem_ecoar_dado() {
        let t = BancoTeste::novo();
        let ruins = [
            chamada("", "x", "2026-11-17", "07:00", &[]),
            chamada("T", "x", "17/11/2026", "07:00", &[]),
            chamada("T", "x", "2026-11-17", "7h", &[]),
            chamada("T", "x", "2026-11-17", "07:00", &[0]),
            chamada("T", "x", "2026-11-17", "07:00", &[4, 4]),
            ChamadaLida { alunos: 0, ..chamada("T", "x", "2026-11-17", "07:00", &[]) },
            ChamadaLida { alunos: 2, ..chamada("T", "x", "2026-11-17", "07:00", &[1, 2, 3]) },
        ];
        for c in &ruins {
            let e = t.banco.gravar_chamada_lida(c).unwrap_err();
            assert!(matches!(e, StorageError::ChamadaInvalida(_)), "{c:?}");
        }
        assert!(t.banco.frequencia_por_turma().unwrap().is_empty());
        assert!(!format!("{:?}", chamada("T", "x", "2026-11-17", "07:00", &[4, 9])).contains('9'));
    }
}
