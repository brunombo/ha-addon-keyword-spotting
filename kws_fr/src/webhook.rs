//! Envoi JSON vers un webhook Home Assistant en HTTP simple (réseau local,
//! sans TLS). Requête HTTP/1.1 minimale, sans dépendance.
//!
//! Via le proxy du Supervisor (`http://supervisor/core/api/...`), le jeton
//! SUPERVISOR_TOKEN est ajouté ; le Supervisor gère seul le TLS de Home Assistant.

use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    host: String,
    port: u16,
    path: String,
    /// Jeton Bearer, envoyé seulement à l'hôte « supervisor ».
    token: Option<String>,
}

impl Target {
    /// Associe le jeton du Supervisor si l'URL vise son proxy ; sans effet sinon,
    /// pour ne jamais transmettre le jeton à un autre hôte.
    pub fn with_supervisor_token(mut self, token: Option<String>) -> Result<Self> {
        if self.host == "supervisor" {
            self.token = Some(token.filter(|t| !t.is_empty()).context(
                "SUPERVISOR_TOKEN absent : ajouter « homeassistant_api: true » dans config.yaml",
            )?);
        }
        Ok(self)
    }

    pub fn parse(url: &str) -> Result<Self> {
        let Some(rest) = url.strip_prefix("http://") else {
            bail!("seules les URL http:// sont prises en charge : {url}");
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) => (h, p.parse().with_context(|| format!("port invalide : {url}"))?),
            None => (authority, 80),
        };
        if host.is_empty() {
            bail!("hôte manquant : {url}");
        }
        Ok(Self { host: host.to_string(), port, path: path.to_string(), token: None })
    }

    /// Envoie `body` et renvoie le code HTTP et le début du corps de la réponse
    /// (sur une ligne, 200 caractères au plus), pour le journal.
    pub fn post_json(&self, body: &str) -> Result<(u16, String)> {
        let addr = (self.host.as_str(), self.port)
            .to_socket_addrs()?
            .next()
            .with_context(|| format!("résolution de {}", self.host))?;
        let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let auth = match &self.token {
            Some(t) => format!("Authorization: Bearer {t}\r\n"),
            None => String::new(),
        };
        write!(
            stream,
            "POST {} HTTP/1.1\r\nHost: {}:{}\r\n{}Content-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{}",
            self.path,
            self.host,
            self.port,
            auth,
            body.len(),
            body
        )?;
        let mut reader = BufReader::new(stream);
        let mut status = String::new();
        reader.read_line(&mut status)?;
        let code = status
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse().ok())
            .with_context(|| format!("réponse HTTP illisible : {status:?}"))?;
        // Reste de la réponse (Connection: close) : en-têtes puis corps.
        let mut rest = Vec::new();
        let _ = reader.take(4096).read_to_end(&mut rest);
        let rest = String::from_utf8_lossy(&rest);
        let body = rest.split_once("\r\n\r\n").map_or("", |(_, b)| b);
        let summary: String = body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
        Ok((code, summary))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyse_url() {
        let t = Target::parse("http://homeassistant:8123/api/webhook/kws").unwrap();
        assert_eq!((t.host.as_str(), t.port, t.path.as_str()), ("homeassistant", 8123, "/api/webhook/kws"));
        assert_eq!(Target::parse("http://ha").unwrap().port, 80);
        assert!(Target::parse("https://ha/x").is_err());
    }

    #[test]
    fn jeton_reserve_au_supervisor() {
        let tok = || Some("abc".to_string());
        let s = Target::parse("http://supervisor/core/api/webhook/x").unwrap();
        assert_eq!(s.clone().with_supervisor_token(tok()).unwrap().token.as_deref(), Some("abc"));
        assert!(s.with_supervisor_token(None).is_err());
        let h = Target::parse("http://homeassistant:8123/api/webhook/x").unwrap();
        assert_eq!(h.with_supervisor_token(tok()).unwrap().token, None);
    }

    #[test]
    fn envoi_vers_serveur_local() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut head = String::new();
            while r.read_line(&mut head).unwrap() > 2 && !head.ends_with("\r\n\r\n") {}
            let len: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("Content-Length: "))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let mut body = vec![0; len];
            std::io::Read::read_exact(&mut r, &mut body).unwrap();
            (&s).write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").unwrap();
            (head, String::from_utf8(body).unwrap())
        });
        let t = Target::parse(&format!("http://127.0.0.1:{port}/api/webhook/x")).unwrap();
        assert_eq!(t.post_json(r#"{"a":1}"#).unwrap(), (200, "ok".to_string()));
        let (head, body) = server.join().unwrap();
        assert!(head.starts_with("POST /api/webhook/x HTTP/1.1\r\n"));
        assert_eq!(body, r#"{"a":1}"#);
    }
}
