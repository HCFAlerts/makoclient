import io.netty.buffer.Unpooled;

class PackWireOracle {
    public static void main(String[] args) throws Exception {
        var request = new hd(args[0], args[1]);
        write(request);
        for (var status : iu.a.values()) {
            write(new iu(args[1], status));
        }
    }

    private static void write(ff<?> packet) throws Exception {
        var buffer = new em(Unpooled.buffer());
        try {
            packet.b(buffer);
            var bytes = new byte[buffer.readableBytes()];
            buffer.readBytes(bytes);
            System.out.println(java.util.HexFormat.of().formatHex(bytes));
        } finally {
            buffer.release();
        }
    }
}
