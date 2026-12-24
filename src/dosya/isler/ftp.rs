pub fn ftp_mu(y: &str) -> bool { let y = y.to_ascii_lowercase(); y.starts_with("ftp://") || y.starts_with("ftps://") }
