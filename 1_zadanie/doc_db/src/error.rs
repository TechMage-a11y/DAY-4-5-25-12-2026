use std::fmt;

pub type DbResult<T> = Result<T, DbError>;

#[derive(Debug, PartialEq, Clone)]
pub enum DbError {
    CollectionAlreadyExists(String),
    CollectionNotFound(String),
    DuplicateId(String),
    InvalidIdType,
    InvalidQuery(String),
    IoError(String),
    ParseError(String),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CollectionAlreadyExists(name) => write!(f, "Коллекция '{}' уже существует", name),
            Self::CollectionNotFound(name) => write!(f, "Коллекция '{}' не найдена", name),
            Self::DuplicateId(id) => write!(f, "Дубликат уникального идентификатора _id: '{}'", id),
            Self::InvalidIdType => write!(f, "Поле '_id' должно быть непустой строкой"),
            Self::InvalidQuery(msg) => write!(f, "Некорректный запрос/фильтр: {}", msg),
            Self::IoError(msg) => write!(f, "Ошибка файловой системы: {}", msg),
            Self::ParseError(msg) => write!(f, "Ошибка формата данных: {}", msg),
        }
    }
}

impl std::error::Error for DbError {}

impl From<std::io::Error> for DbError {
    fn from(err: std::io::Error) -> Self {
        Self::IoError(err.to_string())
    }
}