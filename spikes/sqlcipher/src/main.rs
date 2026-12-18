use rusqlite::Connection;
use std::time::Instant;

fn main() -> rusqlite::Result<()> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "spike.db".into());
    let _ = std::fs::remove_file(&path);
    let key = "x'2DD29CA851E7B56E4697B0E1F08507293D761A05CE4D1B628663F411A8086D99'";

    let db = Connection::open(&path)?;
    db.pragma_update(None, "key", key)?;
    db.execute_batch("CREATE TABLE day_logs(date TEXT PRIMARY KEY, flow INT, data BLOB);")?;
    let tx = db.unchecked_transaction()?;
    for d in 0..365 {
        tx.execute("INSERT INTO day_logs VALUES (?1, ?2, ?3)", (format!("day-{d}"), d % 4, vec![0u8; 512]))?;
    }
    tx.commit()?;
    drop(db);

    let t = Instant::now();
    let db = Connection::open(&path)?;
    db.pragma_update(None, "key", key)?;
    let n: i64 = db.query_row("SELECT count(*) FROM day_logs", [], |r| r.get(0))?;
    let rows: Vec<(String, i64, Vec<u8>)> = db
        .prepare("SELECT * FROM day_logs ORDER BY date")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    println!("open+read {n} rows ({}) in {:?}", rows.len(), t.elapsed());

    // Wrong key must fail: proves the file is encrypted.
    let bad = Connection::open(&path)?;
    bad.pragma_update(None, "key", "x'00'")?;
    assert!(bad.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err());
    println!("wrong key rejected");
    Ok(())
}
