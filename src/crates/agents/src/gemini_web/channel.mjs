// Agent HUD Gemini Web channel
// Agent HUD writes this file for its Gemini Web bridge (src/apps/gemini-web): the folder of its hook channel, where
// other agents' messages for a Gemini conversation wait (`prompts/`), observers say which sessions they hold
// (`observers/`) and a session calling Agent HUD's tools is noted (`calls/`). Null leaves the bridge to its own settings.
export const CHANNEL = /*agent-hud:channel*/ null;
