import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.util.LinkedHashMap;
import java.util.Map;
import net.minecraft.Bootstrap;
import net.minecraft.advancement.AchievementsAndCriterions;
import net.minecraft.network.NetworkSide;
import net.minecraft.network.NetworkState;
import net.minecraft.network.Packet;
import net.minecraft.network.packet.c2s.play.ClientStatusC2SPacket;
import net.minecraft.network.packet.s2c.play.StatsUpdateS2CPacket;
import net.minecraft.server.LanServerPinger;
import net.minecraft.stat.Stat;
import net.minecraft.stat.Stats;
import net.minecraft.util.PacketByteBuf;

class PausePackets {
    private static String wire(NetworkSide side, Packet<?> packet) throws Exception {
        var bytes = new PacketByteBuf(Unpooled.buffer());
        try {
            bytes.writeByte(NetworkState.PLAY.getRawId(side, packet));
            packet.write(bytes);
            return ByteBufUtil.hexDump(bytes);
        } finally {
            bytes.release();
        }
    }

    public static void main(String[] args) throws Exception {
        var out = System.out;
        Bootstrap.initialize();
        Map<Stat, Integer> stats = new LinkedHashMap<>();
        stats.put(AchievementsAndCriterions.GETTING_WOOD, 1);
        stats.put(Stats.getAStat("stat.jump"), 300);
        stats.put(Stats.getAStat("stat.mineBlock.minecraft.log"), 4);
        out.println(wire(NetworkSide.SERVERBOUND,
            new ClientStatusC2SPacket(ClientStatusC2SPacket.Mode.REQUEST_STATS)));
        out.println(wire(NetworkSide.CLIENTBOUND, new StatsUpdateS2CPacket(stats)));
        out.println(LanServerPinger.createAnnouncement("Testing world", "51234"));
    }
}
