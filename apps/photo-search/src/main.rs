mod bus;
mod clip;
mod provider;
mod rank;
mod store;
#[cfg(test)]
mod tests;
mod timing;
mod worker;
fn main() {
    if bus::serve().is_err() {
        std::process::exit(1)
    }
}
