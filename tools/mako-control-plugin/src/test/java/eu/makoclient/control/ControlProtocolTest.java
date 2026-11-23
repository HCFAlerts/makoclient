package eu.makoclient.control;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import org.bukkit.plugin.messaging.Messenger;
import org.junit.Test;

public class ControlProtocolTest {
    @Test
    public void validatesModIds() {
        assertTrue(ControlProtocol.isValidId("*"));
        assertTrue(ControlProtocol.isValidId("freelook"));
        assertTrue(ControlProtocol.isValidId("toggle_sprint_2"));
        assertFalse(ControlProtocol.isValidId(""));
        assertFalse(ControlProtocol.isValidId(null));
        assertFalse(ControlProtocol.isValidId("FreeLook"));
        assertFalse(ControlProtocol.isValidId("free-look"));
        assertFalse(ControlProtocol.isValidId("free look"));
        StringBuilder tooLong = new StringBuilder();
        for (int i = 0; i < 65; i++) {
            tooLong.append('a');
        }
        assertFalse(ControlProtocol.isValidId(tooLong.toString()));
    }

    @Test
    public void cleansReasonsLikeClient() {
        assertEquals("Red text", ControlProtocol.cleanReason("\u00a7cRed\n text"));
        assertNull(ControlProtocol.cleanReason("  \n\t "));
        StringBuilder longText = new StringBuilder();
        for (int i = 0; i < 300; i++) {
            longText.append('x');
        }
        assertEquals(ControlProtocol.MAX_REASON_CHARS, ControlProtocol.cleanReason(longText.toString()).length());
    }

    @Test
    public void parsesHelloMessage() {
        byte[] payload = ("{\"v\":1,\"type\":\"hello\",\"client\":\"mako\",\"mods\":[\"freelook\",\"fps\",\"bad id\",\"cosmetics\"]}")
                .getBytes(StandardCharsets.UTF_8);
        ControlProtocol.HelloMessage hello = ControlProtocol.parseClientMessage(payload);
        assertEquals(1, hello.version);
        StringBuilder nested = new StringBuilder("{\"v\":1,\"type\":\"hello\",\"client\":\"mako\",\"extra\":");
        for (int i = 1; i < ControlProtocol.MAX_JSON_DEPTH; i++) {
            nested.append(i % 2 == 0 ? "{\"a\":" : "[");
        }
        for (int i = ControlProtocol.MAX_JSON_DEPTH - 1; i >= 1; i--) {
            nested.append(i % 2 == 0 ? "}" : "]");
        }
        nested.append(",\"mods\":[\"fps\"]}");
        ControlProtocol.HelloMessage deep = ControlProtocol.parseClientMessage(nested.toString().getBytes(StandardCharsets.UTF_8));
        assertEquals(Arrays.asList("fps"), deep.mods);
        assertEquals("mako", hello.client);
        assertEquals(Arrays.asList("freelook", "fps", "cosmetics"), hello.mods);
    }

    @Test
    public void rejectsBadHelloMessages() {
        byte[][] bad = new byte[][] {
            "not json".getBytes(StandardCharsets.UTF_8),
            "{\"v\":2,\"type\":\"hello\",\"mods\":[]}".getBytes(StandardCharsets.UTF_8),
            "{\"v\":1,\"type\":\"disable\",\"mods\":[]}".getBytes(StandardCharsets.UTF_8),
            new byte[ControlProtocol.MAX_MESSAGE_BYTES + 1]
        };
        for (byte[] payload : bad) {
            try {
                ControlProtocol.parseClientMessage(payload);
                fail("expected IllegalArgumentException");
            } catch (IllegalArgumentException expected) {
            }
        }
    }

    @Test
    public void policyBuildsJoinAndUpdateMessages() {
        ControlProtocol.Policy policy = new ControlProtocol.Policy();
        assertTrue(policy.isEmpty());
        assertTrue(policy.joinMessages(ControlProtocol.DEFAULT_REASON).isEmpty());

        List<byte[]> disableWildcard = policy.disable("*", "Tournament \"mode\"", ControlProtocol.DEFAULT_REASON);
        assertEquals(1, disableWildcard.size());
        assertEquals(
                "{\"v\":1,\"type\":\"disable\",\"mods\":[{\"id\":\"*\",\"reason\":\"Tournament \\\"mode\\\"\"}]}",
                new String(disableWildcard.get(0), StandardCharsets.UTF_8));

        ControlProtocol.EnableResult allowFps = policy.enable("fps");
        assertTrue(allowFps.changed);
        assertEquals(
                "{\"v\":1,\"type\":\"allow\",\"mods\":[\"fps\"]}",
                new String(allowFps.packets.get(0), StandardCharsets.UTF_8));

        List<byte[]> joinPackets = policy.joinMessages(ControlProtocol.DEFAULT_REASON);
        assertEquals(2, joinPackets.size());
        assertEquals(
                "{\"v\":1,\"type\":\"disable\",\"mods\":[{\"id\":\"*\",\"reason\":\"Tournament \\\"mode\\\"\"}]}",
                new String(joinPackets.get(0), StandardCharsets.UTF_8));
        assertEquals(
                "{\"v\":1,\"type\":\"allow\",\"mods\":[\"fps\"]}",
                new String(joinPackets.get(1), StandardCharsets.UTF_8));

        ControlProtocol.EnableResult reset = policy.enable("*");
        assertTrue(reset.changed);
        assertArrayEquals(ControlProtocol.encodeReset(), reset.packets.get(0));
        assertTrue(policy.isEmpty());
    }

    @Test
    public void joinMessagesSplitLongReasonsUnderBukkitLimit() {
        StringBuilder reason = new StringBuilder();
        for (int i = 0; i < ControlProtocol.MAX_REASON_CHARS; i++) {
            reason.append(i % 2 == 0 ? '\u20ac' : '"');
        }
        Map<String, String> specific = new LinkedHashMap<>();
        for (int i = 0; i < ControlProtocol.MAX_RULES; i++) {
            specific.put("mod_" + i, reason.toString());
        }
        Set<String> allowed = new LinkedHashSet<>();
        for (int i = 0; i < ControlProtocol.MAX_RULES; i++) {
            StringBuilder id = new StringBuilder("allowed_" + i + "_");
            while (id.length() < ControlProtocol.MAX_ID_CHARS) {
                id.append('x');
            }
            allowed.add(id.toString());
        }
        ControlProtocol.Policy policy = new ControlProtocol.Policy();
        policy.load(true, reason.toString(), specific, allowed);

        List<byte[]> packets = policy.joinMessages(ControlProtocol.DEFAULT_REASON);
        List<String> disabledIds = new ArrayList<>();
        List<String> allowedIds = new ArrayList<>();
        boolean seenAllow = false;
        Pattern idPattern = Pattern.compile("\\{\"id\":\"([a-z0-9_*]+)\"");
        Pattern allowPattern = Pattern.compile("\"([a-z0-9_]+)\"");
        for (byte[] packet : packets) {
            assertTrue(packet.length <= Messenger.MAX_MESSAGE_SIZE);
            String json = new String(packet, StandardCharsets.UTF_8);
            if (json.startsWith("{\"v\":1,\"type\":\"disable\",\"mods\":[")) {
                assertFalse(seenAllow);
                Matcher m = idPattern.matcher(json);
                while (m.find()) {
                    disabledIds.add(m.group(1));
                }
            } else {
                assertTrue(json.startsWith("{\"v\":1,\"type\":\"allow\",\"mods\":["));
                seenAllow = true;
                String body = json.substring(json.indexOf('[') + 1, json.lastIndexOf(']'));
                Matcher m = allowPattern.matcher(body);
                while (m.find()) {
                    allowedIds.add(m.group(1));
                }
            }
        }
        List<String> expectedDisabled = new ArrayList<>();
        expectedDisabled.add(ControlProtocol.ALL);
        expectedDisabled.addAll(specific.keySet());
        assertEquals(expectedDisabled, disabledIds);
        assertEquals(new ArrayList<>(allowed), allowedIds);
    }

    @Test
    public void rejectsDeeplyNestedMessagesWithoutStackOverflow() throws InterruptedException {
        byte[] arrays = new byte[ControlProtocol.MAX_MESSAGE_BYTES];
        Arrays.fill(arrays, (byte) '[');
        StringBuilder objects = new StringBuilder();
        while (objects.length() + 6 < ControlProtocol.MAX_MESSAGE_BYTES) {
            objects.append("{\"a\":");
        }
        byte[][] payloads = new byte[][] { arrays, objects.toString().getBytes(StandardCharsets.UTF_8) };
        for (byte[] payload : payloads) {
            Throwable[] thrown = new Throwable[1];
            Thread parser = new Thread(null, () -> {
                try {
                    ControlProtocol.parseClientMessage(payload);
                } catch (Throwable t) {
                    thrown[0] = t;
                }
            }, "control-parser", 128 * 1024);
            parser.start();
            parser.join();
            assertTrue(String.valueOf(thrown[0]), thrown[0] instanceof IllegalArgumentException);
        }
    }
}
