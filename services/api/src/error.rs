//! Handler errors. Client errors carry their RFC 7807 body; internal errors carry a message for
//! the log only, and the client sees a bare 500.

use crate::crypto::CryptoError;
use crate::db::DbError;
use api_types::Problem;

#[derive(Debug)]
pub enum ApiError {
    Client(Problem),
    Internal(String),
}

impl ApiError {
    pub fn client(status: u16, title: &str) -> Self {
        Self::Client(Problem::new(status, title))
    }

    pub fn into_problem(self) -> Problem {
        match self {
            Self::Client(p) => p,
            Self::Internal(_) => Problem::new(500, "Internal Server Error"),
        }
    }
}

impl From<DbError> for ApiError {
    fn from(e: DbError) -> Self {
        Self::Internal(e.to_string())
    }
}

impl From<CryptoError> for ApiError {
    fn from(e: CryptoError) -> Self {
        Self::Internal(e.to_string())
    }
}

impl From<tokio_postgres::Error> for ApiError {
    fn from(e: tokio_postgres::Error) -> Self {
        Self::Internal(format!("postgres: {e}"))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
