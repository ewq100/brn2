//! A project is a named selection. Each conversation keeps its own copy.
use super::{Error, Notes, conversations::invalid};
use crate::{Failure, storage};
use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Project {
    pub name: String,
    pub keys: Vec<String>,
}

// Existing conversations store null (whole library) or an array of keys.
// A named selection stores the name and keys together, never a live lookup.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ChatScope {
    Notes(Vec<String>),
    Project(Project),
    #[default]
    Library,
}

impl ChatScope {
    pub fn keys(&self) -> Option<&[String]> {
        match self {
            Self::Library => None,
            Self::Notes(keys) => Some(keys),
            Self::Project(p) => Some(&p.keys),
        }
    }

    pub fn project_name(&self) -> Option<&str> {
        match self {
            Self::Project(p) => Some(&p.name),
            _ => None,
        }
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        name: row.get(0)?,
        keys: serde_json::from_str(&row.get::<_, String>(1)?).map_err(invalid)?,
    })
}

fn missing(name: &str) -> Failure {
    (4, "missing", format!("No project named {name}."))
}

impl Notes {
    pub fn projects(&self) -> Result<Vec<Project>, Error> {
        let mut stmt = self
            .0
            .prepare("SELECT name,keys FROM projects ORDER BY name COLLATE NOCASE,name")?;
        Ok(stmt.query_map([], read)?.collect::<Result<_, _>>()?)
    }

    pub fn project(&self, name: &str) -> Result<Project, Failure> {
        self.0
            .query_row("SELECT name,keys FROM projects WHERE name=?1", [name], read)
            .optional()
            .map_err(|e| storage(e.into()))?
            .ok_or_else(|| missing(name))
    }

    pub fn save_project(&self, name: &str, mut keys: Vec<String>) -> Result<Project, Failure> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) || keys.is_empty() {
            return Err((
                2,
                "input",
                "Give the project a name and choose at least one note.".into(),
            ));
        }
        keys.sort();
        keys.dedup();
        let data = serde_json::to_string(&keys).unwrap();
        let unknown: Option<String> = self
            .0
            .query_row(
                "SELECT value FROM json_each(?1) WHERE NOT EXISTS
                (SELECT 1 FROM revisions WHERE key = value) LIMIT 1",
                [&data],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| storage(e.into()))?;
        if let Some(key) = unknown {
            return Err((
                4,
                "missing",
                format!("No note named {key}. Project unchanged."),
            ));
        }
        self.0
            .execute(
                "INSERT INTO projects VALUES (?1,?2)
            ON CONFLICT(name) DO UPDATE SET keys=excluded.keys",
                [name, &data],
            )
            .map_err(|e| storage(e.into()))?;
        Ok(Project {
            name: name.to_owned(),
            keys,
        })
    }

    pub fn forget_project(&self, name: &str) -> Result<(), Failure> {
        if self
            .0
            .execute("DELETE FROM projects WHERE name=?1", [name])
            .map_err(|e| storage(e.into()))?
            == 0
        {
            return Err(missing(name));
        }
        Ok(())
    }
}
