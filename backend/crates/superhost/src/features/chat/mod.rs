pub mod catalogue;
pub mod dto;
pub mod error;
pub mod headers;
pub mod jobs;
mod repo;
mod routes;
pub mod service;
pub mod socket;
pub mod texts;

pub use routes::router;
