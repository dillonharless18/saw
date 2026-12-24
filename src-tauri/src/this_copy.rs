#[cfg(test)]
mod identity;

pub const APP_ID: &str = env!("SAW_APP_ID");
pub const PRODUCT: &str = env!("SAW_PRODUCT_NAME");

#[cfg(test)]
mod tests;
