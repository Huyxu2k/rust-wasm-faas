wit_bindgen::generate!({
    path: "../../wit",
    world: "faas",
    generate_all,
});

use std::sync::atomic::{AtomicU64, Ordering};

use crate::wasi::http::types::{
    Fields, IncomingRequest, OutgoingBody, OutgoingResponse, ResponseOutparam,
};
use faas::platform::logging::{Level, log};

use faas::platform::sqlite;
use faas::platform::sqlite::{Connection, Value};

struct MyService;

impl Guest for MyService {
    fn migrate() -> Result<(), String> {
        log(Level::Info, "Initialize Database Migration");
        let conn = sqlite::open()?;
        conn.execute("CREATE TABLE IF NOT EXISTS test (id INTEGER PRIMARY KEY, name TEXT)", &[])?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS counter (id INTEGER PRIMARY KEY, value INTEGER NOT NULL)",
            &[],
        )?;
        Ok(())
    }
}

static REQUEST_COUNT: AtomicU64 = AtomicU64::new(0);

impl exports::wasi::http::incoming_handler::Guest for MyService {
    fn handle(_request: IncomingRequest, response_out: ResponseOutparam) {
        // Đọc và cập nhật biến đếm (trong bộ nhớ của instance hiện tại)
        let count = REQUEST_COUNT.fetch_add(1, Ordering::Relaxed) + 1;

        // Cập nhật biến đếm (lưu bền vững trong SQLite) và đọc lại giá trị mới nhất
        let result = sqlite::open().and_then(|conn| {
            increment_counter(&conn)?;
            read_counter(&conn)
        });

        // Trả về biến đếm mới nhất
        match result {
            Ok(total) => {
                let status_msg = format!("Request count: {total} (instance: {count})");
                log(Level::Info, &status_msg);
                send_response(response_out, 200, "text/plain", status_msg.as_bytes());
            }
            Err(e) => {
                let status_msg = format!("Failed to update counter: {e}");
                log(Level::Error, &status_msg);
                send_response(response_out, 500, "text/plain", status_msg.as_bytes());
            }
        }
    }
}

/// Tăng biến đếm trong bảng `counter` (tạo dòng nếu chưa có).
fn increment_counter(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "INSERT INTO counter (id, value) VALUES (1, 1) \
         ON CONFLICT(id) DO UPDATE SET value = value + 1",
        &[],
    )?;
    Ok(())
}

/// Đọc giá trị biến đếm mới nhất.
fn read_counter(conn: &Connection) -> Result<i64, String> {
    let rows = conn.query("SELECT value FROM counter WHERE id = 1", &[])?;
    match rows.first().and_then(|row| row.first()) {
        Some(Value::Integer(v)) => Ok(*v),
        Some(_) => Err("counter value is not an integer".into()),
        None => Err("counter row not found".into()),
    }
}

/// Gửi HTTP response với status, content-type và body cho trước.
fn send_response(response_out: ResponseOutparam, status: u16, content_type: &str, body: &[u8]) {
    let headers = Fields::from_list(&[
        ("content-type".to_string(), content_type.as_bytes().to_vec()),
        ("content-length".to_string(), body.len().to_string().into_bytes()),
    ])
    .unwrap_or_else(|_| Fields::new());

    let response = OutgoingResponse::new(headers);
    let _ = response.set_status_code(status);
    let outgoing_body = response.body().expect("response body already taken");

    // Phải set response trước khi ghi body
    ResponseOutparam::set(response_out, Ok(response));

    {
        let stream = outgoing_body.write().expect("body stream already taken");
        // blocking_write_and_flush chỉ cho phép tối đa 4096 bytes mỗi lần gọi
        for chunk in body.chunks(4096) {
            if let Err(e) = stream.blocking_write_and_flush(chunk) {
                log(Level::Error, &format!("Failed to write response body: {e:?}"));
                break;
            }
        }
        // stream phải được drop trước khi finish body
    }

    if let Err(e) = OutgoingBody::finish(outgoing_body, None) {
        log(Level::Error, &format!("Failed to finish response body: {e:?}"));
    }
}

export!(MyService);
