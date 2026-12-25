#!/bin/sh
set -e
read -r init
echo '{"id":1,"result":{}}'
read -r initialized
read -r account
echo '{"id":2,"result":{"account":{"type":"chatgpt"}}}'
read -r models
echo '{"id":6,"result":{"data":[{"model":"gpt-6.3-astra","supportedReasoningEfforts":[{"reasoningEffort":"persistent"}]},{"model":"test-model","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"high"}]}]}}'
read -r thread
case "$thread" in
    *'"model":"test-model"'*)
        echo '{"id":3,"result":{"model":"test-model","modelProvider":"openai","reasoningEffort":"low","isolatedDynamicTools":true,"thread":{"id":"tmp"}}}' ;;
    *)
        echo '{"id":3,"result":{"model":"gpt-6.3-astra","modelProvider":"openai","reasoningEffort":"persistent","isolatedDynamicTools":true,"thread":{"id":"tmp"}}}' ;;
esac
printf '%s\n' "$thread" > "$HOME/thread"
read -r turn
/bin/cat "$HOME/read"
read -r result
if [ -f "$HOME/proposal" ]; then
    /bin/cat "$HOME/proposal"
    read -r result
fi
printf '%s\n' "$result" > "$HOME/evidence"
printf '%s\n' "$turn" > "$HOME/turn"
while [ -f "$HOME/pause" ]; do /bin/sleep 0.01; done
/bin/cat "$HOME/answer"
echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}'
