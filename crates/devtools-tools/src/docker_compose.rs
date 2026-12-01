//! docker run → docker-compose.yml (heuristic).

use devtools_core::{Availability, Category, NetworkUse, ToolMeta, ids};

pub fn meta() -> ToolMeta {
    ToolMeta {
        id: ids::DOCKER_RUN,
        name: "Docker run → Compose",
        category: Category::Data,
        summary: "把 docker run 粗转为 docker-compose 片段（启发式）。无法识别的参数会单独列出。",
        keywords: &["docker", "compose", "run", "容器"],
        network: NetworkUse::Offline,
        availability: Availability::Ready,
    }
}

pub fn convert_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let t = input.trim();
    if t.is_empty() {
        return Err("粘贴 docker run 命令".into());
    }
    let tokens = tokenize(t);
    if tokens.is_empty() {
        return Err("无法解析命令".into());
    }
    let mut i = 0;
    if tokens[0] == "docker" {
        i = 1;
    }
    if i < tokens.len() && tokens[i] == "run" {
        i += 1;
    }
    let mut name = None;
    let mut image = None;
    let mut ports = Vec::new();
    let mut volumes = Vec::new();
    let mut env = Vec::new();
    let mut restart = None;
    let mut detached = false;
    let mut command = Vec::new();
    let mut unknown = Vec::new();
    while i < tokens.len() {
        let tok = &tokens[i];
        if let Some((flag, value)) = tok.strip_prefix("--").and_then(|rest| rest.split_once('=')) {
            let flag = format!("--{flag}");
            match take_known_eq(
                &flag,
                value,
                &mut name,
                &mut ports,
                &mut volumes,
                &mut env,
                &mut restart,
            ) {
                KnownEq::Handled => {}
                KnownEq::Unknown => unknown.push(tok.clone()),
            }
            i += 1;
            continue;
        }
        match tok.as_str() {
            "-d" | "--detach" => {
                detached = true;
                i += 1;
            }
            "--rm" | "-t" | "--tty" | "-i" | "--interactive" | "--privileged" | "--read-only"
            | "-q" | "--quiet" | "--init" | "--no-healthcheck" => {
                // Valid run flags with no Compose equivalent (or implicit).
                i += 1;
            }
            "--name" => take_value(&tokens, &mut i, &mut name),
            "-p" | "--publish" => take_push(&tokens, &mut i, &mut ports),
            "-v" | "--volume" => take_push(&tokens, &mut i, &mut volumes),
            "-e" | "--env" => take_push(&tokens, &mut i, &mut env),
            "--restart" => take_value(&tokens, &mut i, &mut restart),
            _ if tok.starts_with('-') => {
                let flag = tok.clone();
                i += 1;
                if is_value_flag(&flag) {
                    let value = tokens.get(i).cloned();
                    if value.as_deref().is_some_and(|v| !v.starts_with('-')) {
                        unknown.push(format!("{flag} {}", value.unwrap()));
                        i += 1;
                    } else {
                        unknown.push(format!("{flag}（缺参数）"));
                    }
                } else {
                    // Unknown bool-like flag: do not swallow the image name.
                    unknown.push(flag);
                }
            }
            _ => {
                if image.is_none() {
                    image = Some(tok.clone());
                    i += 1;
                } else {
                    command.push(tok.clone());
                    i += 1;
                }
            }
        }
    }
    let service = name.unwrap_or_else(|| "app".into());
    let image = image.ok_or_else(|| "未找到镜像名".to_string())?;
    let mut yaml = format!("services:\n  {service}:\n    image: {image}\n");
    if detached {
        // compose has no -d; noted
    }
    if let Some(r) = restart {
        yaml.push_str(&format!("    restart: {r}\n"));
    }
    if !ports.is_empty() {
        yaml.push_str("    ports:\n");
        for p in &ports {
            yaml.push_str(&format!("      - \"{p}\"\n"));
        }
    }
    if !volumes.is_empty() {
        yaml.push_str("    volumes:\n");
        for v in &volumes {
            yaml.push_str(&format!("      - {v}\n"));
        }
    }
    if !env.is_empty() {
        yaml.push_str("    environment:\n");
        for e in &env {
            if let Some((k, v)) = e.split_once('=') {
                yaml.push_str(&format!("      {k}: \"{v}\"\n"));
            } else {
                yaml.push_str(&format!("      - {e}\n"));
            }
        }
    }
    if !command.is_empty() {
        yaml.push_str(&format!(
            "    command: {}\n",
            command
                .iter()
                .map(|c| format!("\"{c}\""))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    let mut rows = vec![
        ("docker-compose.yml", yaml),
        ("服务名", service),
        ("镜像", image),
    ];
    if !unknown.is_empty() {
        rows.push((
            "未识别的参数",
            format!(
                "{}（启发式转换已跳过这些参数，请在 compose 中手动核对）",
                unknown.join("、")
            ),
        ));
    }
    Ok(rows)
}

const VALUE_FLAGS: &[&str] = &[
    "--name",
    "-p",
    "--publish",
    "-v",
    "--volume",
    "-e",
    "--env",
    "--restart",
    "-w",
    "--workdir",
    "-u",
    "--user",
    "--network",
    "--hostname",
    "-h",
    "-m",
    "--memory",
    "--cpus",
    "--platform",
    "--pull",
    "--entrypoint",
    "-l",
    "--label",
    "--add-host",
    "--device",
    "--tmpfs",
    "--log-driver",
    "--security-opt",
    "--link",
    "--expose",
    "--runtime",
    "--env-file",
    "--mount",
    "--dns",
    "--ip",
    "--mac-address",
    "--shm-size",
    "--gpus",
    "--pid",
    "--ipc",
    "--uts",
    "--sysctl",
    "--ulimit",
    "--cap-add",
    "--cap-drop",
    "--network-alias",
    "--hostname",
];

fn is_value_flag(flag: &str) -> bool {
    VALUE_FLAGS.iter().any(|k| *k == flag)
}

fn take_value(tokens: &[String], i: &mut usize, dest: &mut Option<String>) {
    *dest = tokens.get(*i + 1).cloned();
    *i += 2;
}

fn take_push(tokens: &[String], i: &mut usize, dest: &mut Vec<String>) {
    if let Some(v) = tokens.get(*i + 1) {
        dest.push(v.clone());
    }
    *i += 2;
}

enum KnownEq {
    Handled,
    Unknown,
}

fn take_known_eq(
    flag: &str,
    value: &str,
    name: &mut Option<String>,
    ports: &mut Vec<String>,
    volumes: &mut Vec<String>,
    env: &mut Vec<String>,
    restart: &mut Option<String>,
) -> KnownEq {
    match flag {
        "--name" => *name = Some(value.to_string()),
        "-p" | "--publish" => ports.push(value.to_string()),
        "-v" | "--volume" => volumes.push(value.to_string()),
        "-e" | "--env" => env.push(value.to_string()),
        "--restart" => *restart = Some(value.to_string()),
        _ => return KnownEq::Unknown,
    }
    KnownEq::Handled
}

fn tokenize(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\n' => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            '"' | '\'' => {
                let quote = ch;
                for c in chars.by_ref() {
                    if c == quote {
                        break;
                    }
                    cur.push(c);
                }
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typical_run() {
        let rows =
            convert_all("docker run -d --name web -p 8080:80 -e FOO=bar nginx:alpine").unwrap();
        assert!(rows[0].1.contains("image: nginx:alpine"));
        assert!(rows[0].1.contains("8080:80"));
        assert!(rows[0].1.contains("FOO"));
        assert!(!rows.iter().any(|(l, _)| *l == "未识别的参数"));
    }

    #[test]
    fn lists_unrecognized_flags() {
        let rows =
            convert_all("docker run --rm --gpus all --network host --unknown-flag nginx:alpine")
                .unwrap();
        let note = rows
            .iter()
            .find(|(l, _)| *l == "未识别的参数")
            .map(|(_, v)| v.as_str())
            .expect("expected unrecognized row");
        assert!(note.contains("--gpus all"), "{note}");
        assert!(note.contains("--network host"), "{note}");
        assert!(note.contains("--unknown-flag"), "{note}");
        assert!(rows[0].1.contains("image: nginx:alpine"));
    }
}
