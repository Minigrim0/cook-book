use serde::{Deserialize, Serialize};
/// Frontend errors definition
use thiserror::Error;

#[derive(Serialize, Deserialize, Error, Debug)]
pub enum RecipeError {
    #[error("No image associated with this recipe")]
    NoImage,
    #[error("Unable to structure the received data")]
    DeserializationFailed,
}
