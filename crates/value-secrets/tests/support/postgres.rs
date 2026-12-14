//! Uses only the explicitly selected task-owned Lima PostgreSQL fixture.
use fastgentic_value_secrets::records::StoreBinding;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::json;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use zeroize::Zeroizing;
pub struct Postgres {
    ssh: PathBuf,
    name: String,
    role: bool,
    database: bool,
    binding: tempfile::TempDir,
    wal_start: String,
}
impl Postgres {
    pub fn new(profile: &StoreBinding, tenant: &str) -> Self {
        Self::with_configuration(profile, None, tenant)
    }
    pub fn with_configuration(
        profile: &StoreBinding,
        configuration: Option<&fastgentic_value_secrets::configuration::StoreBinding>,
        tenant: &str,
    ) -> Self {
        let ssh = PathBuf::from(
            std::env::var_os("FASTGENTIC_TEST_PG_SSH_CONFIG")
                .expect("explicit task-owned PostgreSQL SSH config required"),
        );
        assert!(ssh.is_absolute() && ssh.is_file());
        let mut random = [0; 16];
        SystemRandom::new().fill(&mut random).unwrap();
        let mut fixture = Self {
            ssh,
            name: format!("fg_values_{}", hex::encode(random)),
            role: false,
            database: false,
            binding: tempfile::tempdir().unwrap(),
            wal_start: String::new(),
        };
        fixture.wal_start = String::from_utf8(
            fixture.sql("postgres", "SELECT pg_walfile_name(pg_current_wal_lsn())"),
        )
        .unwrap()
        .trim()
        .into();
        assert!(wal_name(&fixture.wal_start));
        let mut password = Zeroizing::new([0; 32]);
        SystemRandom::new().fill(&mut *password).unwrap();
        let password = Zeroizing::new(hex::encode(*password));
        fixture.sql(
            "postgres",
            &format!(
                "CREATE ROLE {} LOGIN PASSWORD '{}'",
                fixture.name,
                password.as_str()
            ),
        );
        fixture.role = true;
        fixture.sql(
            "postgres",
            &format!("CREATE DATABASE {} OWNER {}", fixture.name, fixture.name),
        );
        fixture.database = true;
        fixture.sql(&fixture.name,&format!("SET ROLE {}; CREATE TABLE fastgentic_schema(singleton BOOLEAN PRIMARY KEY CHECK(singleton),version BIGINT NOT NULL,digest TEXT NOT NULL); INSERT INTO fastgentic_schema VALUES(TRUE,0,'');",fixture.name));
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            fixture.binding.path(),
            std::fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        let ca = fixture.remote(
            "sudo -u postgres openssl x509 -in /var/lib/postgresql/pr10-tls/ca.crt -outform DER",
            None,
        );
        let mut statements = profile.postgres_statements();
        if let Some(configuration) = configuration {
            for (name, statement) in configuration.postgres_statements().as_object().unwrap() {
                assert!(
                    statements
                        .as_object_mut()
                        .unwrap()
                        .insert(name.clone(), statement.clone())
                        .is_none()
                );
            }
        }
        for (name,bytes) in [("password",password.as_bytes().to_vec()),("ca.der",ca),("config.json",serde_json::to_vec(&json!({"tenant":tenant,"user":fixture.name,"database":fixture.name,"endpoint":"127.0.0.1:49370","server_name":"localhost","statements":statements})).unwrap())] {
            let path=fixture.binding.path().join(name);let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
            file.set_permissions(std::fs::Permissions::from_mode(0o600)).unwrap();file.write_all(&bytes).unwrap();file.sync_all().unwrap();
        }
        fixture
    }
    pub fn allow_read_probe(&self) {
        let path = self.binding.path().join("config.json");
        let mut config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        config["statements"]["values_probe"] =
            json!({"sql":"SELECT 1 AS probe","read_only":true,"columns":[["probe","integer"]]});
        std::fs::write(path, serde_json::to_vec(&config).unwrap()).unwrap();
    }
    pub fn path(&self) -> &Path {
        self.binding.path()
    }
    pub fn snapshot(&self) -> Vec<u8> {
        self.remote(&format!("timeout 60s sudo -u postgres pg_dump -p 49370 --no-owner --no-acl --clean --if-exists -d {}",self.name),None)
    }
    pub fn restore_snapshot(&self, bytes: &[u8]) {
        let dump =
            std::str::from_utf8(bytes).expect("native PostgreSQL logical backup must be UTF-8");
        // Only this newly generated fixture database is addressed. Passwords
        // and roles are independently provisioned and never enter the dump.
        self.sql(&self.name, &format!("SET ROLE {};\n{dump}", self.name));
    }
    pub fn verify_restored_snapshot(&self, plaintexts: &[&str]) {
        let values=String::from_utf8(self.sql(&self.name,"SELECT COUNT(*) FROM scoped_values; SELECT COUNT(*) FROM scoped_value_events; SELECT version FROM fastgentic_schema WHERE singleton=TRUE;")).unwrap();
        assert_eq!(values.trim(), "3\n4\n1");
        self.scan_storage(plaintexts);
    }
    fn remote(&self, command: &str, input: Option<&str>) -> Vec<u8> {
        let mut child = Command::new("ssh")
            .args([
                "-o",
                "BatchMode=yes",
                "-o",
                "ConnectTimeout=10",
                "-o",
                "ServerAliveInterval=10",
                "-o",
                "ServerAliveCountMax=2",
                "-F",
            ])
            .arg(&self.ssh)
            .args(["lima-enterprise", command])
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if let Some(input) = input {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
        }
        let output = child.wait_with_output().unwrap();
        if !output.status.success() {
            let mut errors = tempfile::NamedTempFile::new().unwrap();
            errors.write_all(&output.stderr).unwrap();
            let (_, path) = errors.keep().unwrap();
            panic!(
                "isolated PostgreSQL fixture operation failed; private diagnostics {}",
                path.display()
            );
        }
        assert!(
            output.stdout.len() <= 32 * 1024 * 1024,
            "fixture output exceeds scan bound"
        );
        output.stdout
    }
    fn sql(&self, database: &str, sql: &str) -> Vec<u8> {
        assert!(
            database
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        );
        self.remote(
            &format!(
                "timeout 60s sudo -u postgres psql -p 49370 -XAtqw -v ON_ERROR_STOP=1 -v VERBOSITY=sqlstate -d {database}"
            ),
            Some(sql),
        )
    }
    pub fn verify_schema(&self, profile: &StoreBinding) {
        let statements = profile.postgres_statements();
        let mut sql = format!("BEGIN; SET ROLE {};", self.name);
        for name in StoreBinding::statement_names().iter().take(4) {
            sql.push_str(statements[*name]["sql"].as_str().unwrap());
            sql.push(';');
        }
        sql.push_str("ROLLBACK;");
        self.sql(&self.name, &sql);
    }
    pub fn verify_configuration(&self) {
        let count =
            String::from_utf8(self.sql(&self.name, "SELECT COUNT(*) FROM configuration_events"))
                .unwrap();
        assert_eq!(count.trim(), "6");
        let version = String::from_utf8(self.sql(
            &self.name,
            "SELECT version FROM fastgentic_schema WHERE singleton=TRUE",
        ))
        .unwrap();
        assert_eq!(version.trim(), "2");
    }
    pub fn verify(&self, expected_events: u64, plaintexts: &[&str]) {
        let count =
            String::from_utf8(self.sql(&self.name, "SELECT COUNT(*) FROM scoped_value_events"))
                .unwrap();
        assert_eq!(count.trim(), expected_events.to_string());
        let row=String::from_utf8(self.sql(&self.name,"SELECT record_revision||':'||value_version||':'||state||':'||COALESCE(envelope,'') FROM scoped_values")).unwrap();
        assert_eq!(row.trim(), "4:3:removed:");
        self.scan_storage(plaintexts);
    }
    fn scan_storage(&self, plaintexts: &[&str]) {
        self.sql(&self.name, "CHECKPOINT");
        let root = String::from_utf8(self.sql("postgres", "SHOW data_directory")).unwrap();
        let root = root.trim();
        assert!(
            (root.starts_with("/var/lib/postgresql/pr10") || root == "/var/lib/postgresql/17/main")
                && root
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/_-".contains(&b))
        );
        let relation =
            String::from_utf8(self.sql(&self.name, "SELECT pg_relation_filepath('scoped_values')"))
                .unwrap();
        let relation = relation.trim();
        assert!(
            relation.starts_with("base/")
                && relation
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b"base/".contains(&b))
        );
        let table = self.remote(
            &format!("timeout 30s sudo -u postgres head -c 33554433 {root}/{relation}"),
            None,
        );
        scan(&table, plaintexts);
        let end =
            String::from_utf8(self.sql("postgres", "SELECT pg_walfile_name(pg_current_wal_lsn())"))
                .unwrap();
        let end = end.trim();
        assert!(wal_name(end));
        let names = String::from_utf8(
            self.sql("postgres", "SELECT name FROM pg_ls_waldir() ORDER BY name"),
        )
        .unwrap();
        let mut scanned = 0;
        for name in names
            .lines()
            .filter(|name| wal_name(name) && *name >= self.wal_start.as_str() && *name <= end)
        {
            let bytes = self.remote(
                &format!("timeout 30s sudo -u postgres head -c 33554433 {root}/pg_wal/{name}"),
                None,
            );
            scan(&bytes, plaintexts);
            scanned += 1;
        }
        assert!(scanned > 0, "no actual WAL segment was scanned");
        println!(
            "independent PostgreSQL table and {scanned} actual WAL segment scans contained no fixture plaintext"
        );
    }
}
fn scan(bytes: &[u8], plaintexts: &[&str]) {
    for plaintext in plaintexts {
        assert!(
            !bytes
                .windows(plaintext.len())
                .any(|part| part == plaintext.as_bytes()),
            "fixture plaintext entered PostgreSQL table/WAL"
        );
    }
}
fn wal_name(name: &str) -> bool {
    name.len() == 24 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}
impl Drop for Postgres {
    fn drop(&mut self) {
        // The flags become true only after successful creation of these random
        // fixture-owned resources. Never drop an existing or unowned database.
        if self.database {
            let _ = std::panic::catch_unwind(|| {
                self.sql(
                    "postgres",
                    &format!("DROP DATABASE {} WITH (FORCE)", self.name),
                )
            });
        }
        if self.role {
            let _ = std::panic::catch_unwind(|| {
                self.sql("postgres", &format!("DROP ROLE {}", self.name))
            });
        }
    }
}
