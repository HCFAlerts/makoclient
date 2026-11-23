package eu.makoclient.control;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;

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
}
