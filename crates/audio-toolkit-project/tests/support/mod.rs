use redb::{Database, ReadableTable, TableDefinition};
use serde_json::Value;
use std::path::Path;

pub const MANIFEST: TableDefinition<&str, &[u8]> = TableDefinition::new("manifest");

pub fn manifest(tx: &redb::ReadTransaction) -> Value {
    let table = tx.open_table(MANIFEST).unwrap();
    let bytes = table.get("manifest").unwrap().unwrap();
    serde_json::from_slice(bytes.value()).unwrap()
}

pub fn edit_manifest(path: &Path, change: impl FnOnce(&mut Value)) {
    let db = Database::open(path).unwrap();
    let tx = db.begin_write().unwrap();
    {
        let mut table = tx.open_table(MANIFEST).unwrap();
        let mut json =
            serde_json::from_slice(table.get("manifest").unwrap().unwrap().value()).unwrap();
        change(&mut json);
        table
            .insert("manifest", serde_json::to_vec(&json).unwrap().as_slice())
            .unwrap();
    }
    tx.commit().unwrap();
    db.close().unwrap();
}
