use xtask::http::{Answer, answer, request};

#[test]
fn a_request_closes_its_connection_and_carries_a_token_and_a_body_of_its_length() {
    let get = request("GET", "127.0.0.1:18123", "/api/states", Some("t0k"), None);
    assert_eq!(
        String::from_utf8_lossy(&get),
        "GET /api/states HTTP/1.1\r\nHost: 127.0.0.1:18123\r\nConnection: close\r\nAccept: application/json\r\nAuthorization: Bearer t0k\r\nContent-Length: 0\r\n\r\n"
    );
    let post = request(
        "POST",
        "h",
        "/p",
        None,
        Some(("application/json", br#"{"a":1}"#)),
    );
    assert_eq!(
        String::from_utf8_lossy(&post),
        "POST /p HTTP/1.1\r\nHost: h\r\nConnection: close\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: 7\r\n\r\n{\"a\":1}"
    );
}

#[test]
fn an_answer_takes_a_body_of_its_length_or_of_its_chunks() {
    assert_eq!(
        answer(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Type: text/plain\r\n\r\nokextra"),
        Some(Answer {
            status: 200,
            body: b"ok".to_vec(),
        })
    );
    assert_eq!(
        answer(b"HTTP/1.1 201 Created\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n6;x=y\r\npedia \r\n0\r\n\r\n"),
        Some(Answer {
            status: 201,
            body: b"Wikipedia ".to_vec(),
        })
    );
    assert_eq!(
        answer(b"HTTP/1.1 404 Not Found\r\n\r\nmissing"),
        Some(Answer {
            status: 404,
            body: b"missing".to_vec(),
        }),
        "a body without a length runs to the end of the connection"
    );
    for cut in [
        &b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n"[..],
        b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nok",
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWi",
        b"garbage\r\n\r\n",
    ] {
        assert_eq!(answer(cut), None, "{}", String::from_utf8_lossy(cut));
    }
}
