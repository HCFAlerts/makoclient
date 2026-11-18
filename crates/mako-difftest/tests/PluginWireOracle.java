import io.netty.buffer.Unpooled;
import java.lang.reflect.Modifier;
import java.util.jar.JarFile;

class PluginWireOracle {
    public static void main(String[] args) throws Exception {
        var brand = net.minecraft.client.ClientBrandRetriever.getClientModName();
        System.out.println(brand);
        var packets = new java.util.TreeSet<String>();
        try (var jar = new JarFile(args[0])) {
            var entries = jar.entries();
            while (entries.hasMoreElements()) {
                var name = entries.nextElement().getName();
                if (!name.endsWith(".class") || name.contains("/")) {
                    continue;
                }
                try {
                    var type = Class.forName(name.substring(0, name.length() - 6), false, PluginWireOracle.class.getClassLoader());
                    if (!ff.class.isAssignableFrom(type) || Modifier.isAbstract(type.getModifiers())) {
                        continue;
                    }
                    for (var constructor : type.getConstructors()) {
                        var params = constructor.getParameterTypes();
                        if (params.length == 2 && params[0] == String.class && params[1] == em.class) {
                            packets.add(type.getName());
                        }
                    }
                } catch (LinkageError skipped) {
                }
            }
        }
        for (var name : packets) {
            var type = Class.forName(name);
            var buffer = new em(Unpooled.buffer());
            var channel = args[1];
            var data = new em(Unpooled.buffer());
            data.a(brand);
            var packet = (ff<?>) type.getConstructor(String.class, em.class).newInstance(channel, data);
            var out = new em(Unpooled.buffer());
            packet.b(out);
            var bytes = new byte[out.readableBytes()];
            out.readBytes(bytes);
            System.out.println(java.util.HexFormat.of().formatHex(bytes));
            buffer.release();
        }
    }
}
