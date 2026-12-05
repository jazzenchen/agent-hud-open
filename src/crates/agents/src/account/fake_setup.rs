//! What a test puts in a `FakeHost` before a reading.
use super::*;

impl FakeHost {
    pub fn file(mut self, path: &str, text: &str) -> Self {
        self.files
            .insert(path.into(), Answer::Found(text.as_bytes().to_vec()));
        self
    }
    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.env.insert(name.into(), value.into());
        self
    }
    pub fn answer(mut self, url: &str, body: Result<Value, HttpFailure>) -> Self {
        self.web.insert(url.into(), body);
        self
    }
    /// `answer`, only for a request sending this `Authorization`.
    pub fn answer_for(
        mut self,
        url: &str,
        authorization: &str,
        body: Result<Value, HttpFailure>,
    ) -> Self {
        self.web_for
            .insert((url.into(), authorization.into()), body);
        self
    }
}
