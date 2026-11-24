package eu.makoclient.control;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.bukkit.plugin.messaging.Messenger;

public final class ControlProtocol {
    public static final String CHANNEL = "mako:control";
    public static final int VERSION = 1;
    public static final int MAX_MESSAGE_BYTES = 32 * 1024;
    public static final int MAX_RULES = 256;
    public static final int MAX_ID_CHARS = 64;
    public static final int MAX_REASON_CHARS = 200;
    public static final int MAX_JSON_DEPTH = 32;
    public static final String ALL = "*";
    public static final String DEFAULT_REASON = "Disabled by this server.";
    public static final int MAX_PACKET_BYTES = Math.min(MAX_MESSAGE_BYTES, Messenger.MAX_MESSAGE_SIZE);
    private static final byte[] DISABLE_HEAD =
            ("{\"v\":" + VERSION + ",\"type\":\"disable\",\"mods\":[").getBytes(StandardCharsets.UTF_8);
    private static final byte[] ALLOW_HEAD =
            ("{\"v\":" + VERSION + ",\"type\":\"allow\",\"mods\":[").getBytes(StandardCharsets.UTF_8);
    private static final byte[] TAIL = "]}".getBytes(StandardCharsets.UTF_8);

    private ControlProtocol() {
    }

    public static boolean isValidId(String id) {
        if (id == null || id.isEmpty()) {
            return false;
        }
        if (ALL.equals(id)) {
            return true;
        }
        if (id.length() > MAX_ID_CHARS) {
            return false;
        }
        for (int i = 0; i < id.length(); i++) {
            char c = id.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_';
            if (!ok) {
                return false;
            }
        }
        return true;
    }

    public static String cleanReason(String text) {
        if (text == null) {
            return null;
        }
        StringBuilder out = new StringBuilder();
        int count = 0;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c == '\u00a7') {
                if (i + 1 < text.length()) {
                    i++;
                }
                continue;
            }
            if (Character.isISOControl(c)) {
                continue;
            }
            int codePoint = text.codePointAt(i);
            int charCount = Character.charCount(codePoint);
            if (count >= MAX_REASON_CHARS) {
                break;
            }
            out.appendCodePoint(codePoint);
            count++;
            if (charCount == 2) {
                i++;
            }
        }
        String trimmed = out.toString().trim();
        return trimmed.isEmpty() ? null : trimmed;
    }

    public static String resolveReason(String reason, String defaultReason) {
        String cleaned = cleanReason(reason);
        if (cleaned != null) {
            return cleaned;
        }
        String fallback = cleanReason(defaultReason);
        return fallback != null ? fallback : DEFAULT_REASON;
    }

    public static byte[] encodeDisable(List<DisableRule> rules, String defaultReason) {
        int limit = Math.min(rules.size(), MAX_RULES);
        List<byte[]> fragments = new ArrayList<>(limit);
        for (int i = 0; i < limit; i++) {
            fragments.add(disableFragment(rules.get(i), defaultReason));
        }
        return join(DISABLE_HEAD, fragments);
    }

    public static byte[] encodeAllow(List<String> ids) {
        int limit = Math.min(ids.size(), MAX_RULES);
        List<byte[]> fragments = new ArrayList<>(limit);
        for (int i = 0; i < limit; i++) {
            fragments.add(allowFragment(ids.get(i)));
        }
        return join(ALLOW_HEAD, fragments);
    }

    static List<byte[]> encodeDisableBatches(List<DisableRule> rules, String defaultReason) {
        List<byte[]> fragments = new ArrayList<>(rules.size());
        for (DisableRule rule : rules) {
            fragments.add(disableFragment(rule, defaultReason));
        }
        return batches(DISABLE_HEAD, fragments);
    }

    static List<byte[]> encodeAllowBatches(List<String> ids) {
        List<byte[]> fragments = new ArrayList<>(ids.size());
        for (String id : ids) {
            fragments.add(allowFragment(id));
        }
        return batches(ALLOW_HEAD, fragments);
    }

    private static byte[] disableFragment(DisableRule rule, String defaultReason) {
        StringBuilder json = new StringBuilder(64);
        json.append("{\"id\":");
        appendJsonString(json, rule.id);
        json.append(",\"reason\":");
        appendJsonString(json, resolveReason(rule.reason, defaultReason));
        json.append('}');
        return json.toString().getBytes(StandardCharsets.UTF_8);
    }

    private static byte[] allowFragment(String id) {
        StringBuilder json = new StringBuilder(id.length() + 2);
        appendJsonString(json, id);
        return json.toString().getBytes(StandardCharsets.UTF_8);
    }

    private static List<byte[]> batches(byte[] head, List<byte[]> fragments) {
        List<byte[]> out = new ArrayList<>();
        int start = 0;
        while (start < fragments.size()) {
            int size = head.length + TAIL.length + fragments.get(start).length;
            int end = start + 1;
            while (end < fragments.size() && end - start < MAX_RULES) {
                int next = size + 1 + fragments.get(end).length;
                if (next > MAX_PACKET_BYTES) {
                    break;
                }
                size = next;
                end++;
            }
            out.add(join(head, fragments.subList(start, end)));
            start = end;
        }
        return out;
    }

    private static byte[] join(byte[] head, List<byte[]> fragments) {
        ByteArrayOutputStream out = new ByteArrayOutputStream(256);
        out.write(head, 0, head.length);
        for (int i = 0; i < fragments.size(); i++) {
            if (i > 0) {
                out.write(',');
            }
            byte[] fragment = fragments.get(i);
            out.write(fragment, 0, fragment.length);
        }
        out.write(TAIL, 0, TAIL.length);
        return out.toByteArray();
    }

    public static byte[] encodeReset() {
        return ("{\"v\":" + VERSION + ",\"type\":\"reset\"}").getBytes(StandardCharsets.UTF_8);
    }

    public static HelloMessage parseClientMessage(byte[] data) {
        if (data == null || data.length > MAX_MESSAGE_BYTES) {
            throw new IllegalArgumentException("control message exceeds " + MAX_MESSAGE_BYTES + " bytes");
        }
        String text = new String(data, StandardCharsets.UTF_8);
        Object parsed = new JsonParser(text).parseRoot();
        if (!(parsed instanceof Map<?, ?>)) {
            throw new IllegalArgumentException("control message is not a JSON object");
        }
        @SuppressWarnings("unchecked")
        Map<String, Object> root = (Map<String, Object>) parsed;
        Object versionValue = root.get("v");
        if (!(versionValue instanceof Number)) {
            throw new IllegalArgumentException("control message has no numeric version");
        }
        int version = ((Number) versionValue).intValue();
        if (version != VERSION) {
            throw new IllegalArgumentException("unsupported control message version: " + version);
        }
        Object typeValue = root.get("type");
        if (!(typeValue instanceof String)) {
            throw new IllegalArgumentException("control message missing type");
        }
        String type = (String) typeValue;
        if (!"hello".equals(type)) {
            throw new IllegalArgumentException("unexpected client control message type: " + type);
        }
        Object clientValue = root.get("client");
        String client = clientValue instanceof String ? (String) clientValue : "unknown";
        Object modsValue = root.get("mods");
        List<String> mods = new ArrayList<>();
        if (modsValue instanceof List<?>) {
            for (Object entry : (List<?>) modsValue) {
                if (entry instanceof String) {
                    String id = (String) entry;
                    if (isValidId(id)) {
                        mods.add(id);
                    }
                }
            }
        }
        return new HelloMessage(version, client, Collections.unmodifiableList(mods));
    }

    static void appendJsonString(StringBuilder out, String value) {
        out.append('"');
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"':
                    out.append("\\\"");
                    break;
                case '\\':
                    out.append("\\\\");
                    break;
                case '\b':
                    out.append("\\b");
                    break;
                case '\f':
                    out.append("\\f");
                    break;
                case '\n':
                    out.append("\\n");
                    break;
                case '\r':
                    out.append("\\r");
                    break;
                case '\t':
                    out.append("\\t");
                    break;
                default:
                    if (c < 0x20) {
                        out.append(String.format("\\u%04x", (int) c));
                    } else {
                        out.append(c);
                    }
                    break;
            }
        }
        out.append('"');
    }

    public static final class DisableRule {
        public final String id;
        public final String reason;

        public DisableRule(String id, String reason) {
            this.id = id;
            this.reason = reason;
        }
    }

    public static final class HelloMessage {
        public final int version;
        public final String client;
        public final List<String> mods;

        public HelloMessage(int version, String client, List<String> mods) {
            this.version = version;
            this.client = client;
            this.mods = mods;
        }
    }

    public static final class Policy {
        private boolean disableAll;
        private String allReason;
        private final Map<String, String> disabled = new LinkedHashMap<>();
        private final Set<String> allowed = new LinkedHashSet<>();

        public synchronized void clear() {
            disableAll = false;
            allReason = null;
            disabled.clear();
            allowed.clear();
        }

        public synchronized List<byte[]> disable(String id, String reason, String defaultReason) {
            if (!isValidId(id)) {
                throw new IllegalArgumentException("invalid mod id: " + id);
            }
            String cleaned = cleanReason(reason);
            if (ALL.equals(id)) {
                disableAll = true;
                allReason = cleaned;
                disabled.clear();
                allowed.clear();
            } else {
                allowed.remove(id);
                if (disabled.size() < MAX_RULES || disabled.containsKey(id)) {
                    disabled.put(id, cleaned);
                }
            }
            return Collections.singletonList(
                    encodeDisable(Collections.singletonList(new DisableRule(id, cleaned)), defaultReason));
        }

        public synchronized EnableResult enable(String id) {
            if (!isValidId(id)) {
                throw new IllegalArgumentException("invalid mod id: " + id);
            }
            if (ALL.equals(id)) {
                boolean hadRules = disableAll || !disabled.isEmpty() || !allowed.isEmpty();
                clear();
                return new EnableResult(hadRules, Collections.singletonList(encodeReset()));
            }
            boolean removed = disabled.remove(id) != null;
            boolean addedException = false;
            if (disableAll && allowed.size() < MAX_RULES) {
                addedException = allowed.add(id);
            }
            boolean changed = removed || addedException;
            return new EnableResult(changed, Collections.singletonList(encodeAllow(Collections.singletonList(id))));
        }

        public synchronized void load(boolean disableAll, String allReason, Map<String, String> specific, Set<String> allowedIds) {
            clear();
            this.disableAll = disableAll;
            this.allReason = cleanReason(allReason);
            for (Map.Entry<String, String> entry : specific.entrySet()) {
                if (isValidId(entry.getKey()) && !ALL.equals(entry.getKey()) && disabled.size() < MAX_RULES) {
                    disabled.put(entry.getKey(), cleanReason(entry.getValue()));
                }
            }
            if (this.disableAll) {
                for (String id : allowedIds) {
                    if (isValidId(id) && !ALL.equals(id) && !disabled.containsKey(id) && allowed.size() < MAX_RULES) {
                        allowed.add(id);
                    }
                }
            }
        }

        public synchronized boolean isDisableAll() {
            return disableAll;
        }

        public synchronized String getAllReason() {
            return allReason;
        }

        public synchronized Map<String, String> getDisabled() {
            return Collections.unmodifiableMap(new LinkedHashMap<>(disabled));
        }

        public synchronized Set<String> getAllowed() {
            return Collections.unmodifiableSet(new LinkedHashSet<>(allowed));
        }

        public synchronized boolean isEmpty() {
            return !disableAll && disabled.isEmpty();
        }

        public synchronized List<byte[]> joinMessages(String defaultReason) {
            if (isEmpty()) {
                return Collections.emptyList();
            }
            List<byte[]> out = new ArrayList<>();
            List<DisableRule> rules = new ArrayList<>();
            if (disableAll) {
                rules.add(new DisableRule(ALL, allReason));
            }
            for (Map.Entry<String, String> entry : disabled.entrySet()) {
                rules.add(new DisableRule(entry.getKey(), entry.getValue()));
            }
            out.addAll(encodeDisableBatches(rules, defaultReason));
            if (disableAll && !allowed.isEmpty()) {
                out.addAll(encodeAllowBatches(new ArrayList<>(allowed)));
            }
            return out;
        }
    }

    public static final class EnableResult {
        public final boolean changed;
        public final List<byte[]> packets;

        public EnableResult(boolean changed, List<byte[]> packets) {
            this.changed = changed;
            this.packets = packets;
        }
    }

    private static final class JsonParser {
        private final String input;
        private int pos;
        private int depth;

        JsonParser(String input) {
            this.input = input;
        }

        Object parseRoot() {
            skipWhitespace();
            Object value = parseValue();
            skipWhitespace();
            if (pos != input.length()) {
                throw new IllegalArgumentException("trailing JSON content");
            }
            return value;
        }

        private Object parseValue() {
            skipWhitespace();
            if (pos >= input.length()) {
                throw new IllegalArgumentException("unexpected end of JSON");
            }
            char c = input.charAt(pos);
            switch (c) {
                case '{':
                    return parseObject();
                case '[':
                    return parseArray();
                case '"':
                    return parseString();
                case 't':
                    expectLiteral("true");
                    return Boolean.TRUE;
                case 'f':
                    expectLiteral("false");
                    return Boolean.FALSE;
                case 'n':
                    expectLiteral("null");
                    return null;
                default:
                    if (c == '-' || (c >= '0' && c <= '9')) {
                        return parseNumber();
                    }
                    throw new IllegalArgumentException("unexpected JSON token at index " + pos);
            }
        }

        private void enter() {
            if (++depth > MAX_JSON_DEPTH) {
                throw new IllegalArgumentException("JSON nested deeper than " + MAX_JSON_DEPTH + " levels");
            }
        }

        private Map<String, Object> parseObject() {
            enter();
            pos++;
            Map<String, Object> map = new LinkedHashMap<>();
            skipWhitespace();
            if (peek('}')) {
                pos++;
                depth--;
                return map;
            }
            while (true) {
                skipWhitespace();
                if (!peek('"')) {
                    throw new IllegalArgumentException("expected JSON key at index " + pos);
                }
                String key = parseString();
                skipWhitespace();
                expect(':');
                Object value = parseValue();
                map.put(key, value);
                skipWhitespace();
                if (peek('}')) {
                    pos++;
                    depth--;
                    return map;
                }
                expect(',');
            }
        }

        private List<Object> parseArray() {
            enter();
            pos++;
            List<Object> list = new ArrayList<>();
            skipWhitespace();
            if (peek(']')) {
                pos++;
                depth--;
                return list;
            }
            while (true) {
                list.add(parseValue());
                skipWhitespace();
                if (peek(']')) {
                    pos++;
                    depth--;
                    return list;
                }
                expect(',');
            }
        }

        private String parseString() {
            expect('"');
            StringBuilder out = new StringBuilder();
            while (pos < input.length()) {
                char c = input.charAt(pos++);
                if (c == '"') {
                    return out.toString();
                }
                if (c == '\\') {
                    if (pos >= input.length()) {
                        throw new IllegalArgumentException("unterminated JSON escape");
                    }
                    char esc = input.charAt(pos++);
                    switch (esc) {
                        case '"':
                        case '\\':
                        case '/':
                            out.append(esc);
                            break;
                        case 'b':
                            out.append('\b');
                            break;
                        case 'f':
                            out.append('\f');
                            break;
                        case 'n':
                            out.append('\n');
                            break;
                        case 'r':
                            out.append('\r');
                            break;
                        case 't':
                            out.append('\t');
                            break;
                        case 'u':
                            if (pos + 4 > input.length()) {
                                throw new IllegalArgumentException("short unicode escape");
                            }
                            String hex = input.substring(pos, pos + 4);
                            pos += 4;
                            out.append((char) Integer.parseInt(hex, 16));
                            break;
                        default:
                            throw new IllegalArgumentException("bad JSON escape: \\" + esc);
                    }
                } else {
                    out.append(c);
                }
            }
            throw new IllegalArgumentException("unterminated JSON string");
        }

        private Number parseNumber() {
            int start = pos;
            if (peek('-')) {
                pos++;
            }
            while (pos < input.length() && Character.isDigit(input.charAt(pos))) {
                pos++;
            }
            boolean decimal = false;
            if (peek('.')) {
                decimal = true;
                pos++;
                while (pos < input.length() && Character.isDigit(input.charAt(pos))) {
                    pos++;
                }
            }
            if (peek('e') || peek('E')) {
                decimal = true;
                pos++;
                if (peek('+') || peek('-')) {
                    pos++;
                }
                while (pos < input.length() && Character.isDigit(input.charAt(pos))) {
                    pos++;
                }
            }
            String token = input.substring(start, pos);
            try {
                return decimal ? Double.valueOf(token) : Long.valueOf(token);
            } catch (NumberFormatException e) {
                throw new IllegalArgumentException("invalid JSON number: " + token, e);
            }
        }

        private void expectLiteral(String literal) {
            if (!input.startsWith(literal, pos)) {
                throw new IllegalArgumentException("expected " + literal + " at index " + pos);
            }
            pos += literal.length();
        }

        private void expect(char expected) {
            if (pos >= input.length() || input.charAt(pos) != expected) {
                throw new IllegalArgumentException("expected '" + expected + "' at index " + pos);
            }
            pos++;
        }

        private boolean peek(char c) {
            return pos < input.length() && input.charAt(pos) == c;
        }

        private void skipWhitespace() {
            while (pos < input.length() && Character.isWhitespace(input.charAt(pos))) {
                pos++;
            }
        }
    }
}
