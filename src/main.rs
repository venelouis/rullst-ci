use release_line::answer;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

/// Written into the program when it is built. It cannot change afterwards.
const RELEASE: &str = match option_env!("RELEASE") {
    Some(release) => release,
    None => "local",
};

fn main() -> io::Result<()> {
    let address = std::env::var("ADDRESS").unwrap_or_else(|_| "127.0.0.1:8080".to_owned());
    let listener = TcpListener::bind(&address)?;
    println!("{RELEASE} at {address}");
    for visitor in listener.incoming().flatten() {
        // One bad visit does not stop the application.
        let _ = serve(&visitor);
    }
    Ok(())
}

/// Enough for this lab. A real application uses a framework such as Rullst.
fn serve(mut visitor: &TcpStream) -> io::Result<()> {
    let patience = Some(Duration::from_secs(2));
    visitor.set_read_timeout(patience)?;
    visitor.set_write_timeout(patience)?;
    let mut request = BufReader::new(visitor.take(4096));
    let mut first = String::new();
    request.read_line(&mut first)?;
    let mut header = String::new();
    while request.read_line(&mut header)? > 2 {
        header.clear();
    }
    let path = first.split(' ').nth(1).unwrap_or("/");
    let (status, text) = answer(path, RELEASE);
    let size = text.len();
    write!(
        visitor,
        "HTTP/1.1 {status} -\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{text}"
    )
}
