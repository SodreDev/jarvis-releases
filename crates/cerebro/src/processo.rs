//! O grupo de processos do agente: parar o cérebro leva junto o que ele abriu (um build, um
//! servidor MCP), não só o processo principal.
//!
//! Origem: adaptado do Orchestrator, `crates/cli-adapter/src/harness.rs` (`FimDoTurno` e o
//! `process_group(0)` do `run`), commit `1e6b6b6`. O Orchestrator é PolyForm Noncommercial 1.0.0;
//! o autor (o dono dos dois projetos) relicenciou este trecho como Apache-2.0 para o Jarvis
//! (decisão de 2026-12-09, ver `NOTICE`). Mudanças: sem o `cgroup.kill` do escopo systemd (o
//! Jarvis ainda não isola o agente num escopo), o guarda vive enquanto o processo vive (e não um
//! turno), ganhou `matar()` para o prazo do cancelamento, e o grupo é morto também quando o agente
//! sai sozinho (antes de colher o líder), para não deixar órfãos os servidores MCP que ele abriu.

#[cfg(unix)]
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

/// Mata o grupo de processos do agente quando cai ou quando chamado (uma vez só).
#[derive(Debug)]
pub(crate) struct GrupoDoProcesso {
    pid: Option<u32>,
    armado: AtomicBool,
}

impl GrupoDoProcesso {
    pub(crate) fn new(pid: Option<u32>) -> Self {
        Self {
            pid,
            armado: AtomicBool::new(true),
        }
    }

    /// Mata o grupo inteiro agora (uma vez).
    pub(crate) fn matar(&self) {
        if !self.armado.swap(false, Ordering::SeqCst) {
            return;
        }
        #[cfg(unix)]
        if let Some(pid) = self.pid {
            // O filho foi criado com `process_group(0)`: o grupo tem o pid dele.
            let _ = Command::new("kill")
                .args(["-KILL", "--", &format!("-{pid}")])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

impl Drop for GrupoDoProcesso {
    fn drop(&mut self) {
        self.matar();
    }
}
