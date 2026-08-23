pub fn try_operator(x: i32) -> Result<i32, String> {
    let y = parse(x)?;
    Ok(y + 1)
}

fn parse(x: i32) -> Result<i32, String> {
    Ok(x)
}
