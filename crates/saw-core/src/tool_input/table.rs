use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize)]
pub(super) struct ToolTable {
    fields: Vec<String>,
    #[serde(default)]
    operations: Vec<String>,
    pub(super) unused: Map<String, Value>,
    #[serde(default)]
    pub(super) switches: Vec<String>,
    #[serde(default)]
    each: BTreeMap<String, ToolTable>,
}

static TABLES: LazyLock<BTreeMap<String, ToolTable>> =
    LazyLock::new(|| serde_json::from_str(include_str!("tools.json")).expect("the tool table is plain data"));

pub(super) fn table_of(tool: &str) -> Option<&'static ToolTable> {
    TABLES.get(tool)
}

pub(super) fn table_of_each(tool: &str, list: &str) -> Option<&'static ToolTable> {
    table_of(tool)?.each.get(list)
}

pub fn fields_of_each(tool: &str, list: &str) -> &'static [String] {
    table_of_each(tool, list).map_or(&[], |table| &table.fields)
}

pub fn fields_of(tool: &str) -> &'static [String] {
    table_of(tool).map_or(&[], |table| &table.fields)
}

pub fn operations_of(tool: &str) -> &'static [String] {
    table_of(tool).map_or(&[], |table| &table.operations)
}
