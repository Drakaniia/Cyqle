//! Prints the generated OpenAPI 3.1 spec to stdout.

fn main() {
    println!("{}", api_types::openapi::spec_json());
}
