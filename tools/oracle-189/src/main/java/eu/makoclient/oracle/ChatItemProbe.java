package eu.makoclient.oracle;

import com.google.gson.GsonBuilder;
import com.google.gson.Gson;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.File;
import java.io.IOException;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.TreeMap;
import java.util.Map;
import net.minecraft.block.Block;
import net.minecraft.client.MinecraftClient;
import net.minecraft.enchantment.Enchantment;
import net.minecraft.enchantment.EnchantmentLevelEntry;
import net.minecraft.item.EnchantedBookItem;
import net.minecraft.item.Item;
import net.minecraft.item.ItemStack;
import net.minecraft.nbt.NbtException;
import net.minecraft.nbt.NbtInt;
import net.minecraft.nbt.NbtList;
import net.minecraft.nbt.NbtString;
import net.minecraft.nbt.StringNbtReader;
import net.minecraft.text.Text;

final class ChatItemProbe {
	private static final Gson GSON = new GsonBuilder().disableHtmlEscaping().setPrettyPrinting().create();

	private ChatItemProbe() {
	}

	private static final String MODIFIER = "{AttributeName:\"%s\",Name:\"probe\",Amount:%s,Operation:%d,UUIDMost:%dL,UUIDLeast:1L}";

	private static final String[][] TOOLTIP_SAMPLES = {
		{"diamond_sword", "{id:\"minecraft:diamond_sword\",Count:1b,Damage:0s}"},
		{"iron_sword", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s}"},
		{"golden_sword", "{id:\"minecraft:golden_sword\",Count:1b,Damage:0s}"},
		{"diamond_axe", "{id:\"minecraft:diamond_axe\",Count:1b,Damage:0s}"},
		{"golden_pickaxe", "{id:\"minecraft:golden_pickaxe\",Count:1b,Damage:0s}"},
		{"wooden_shovel", "{id:\"minecraft:wooden_shovel\",Count:1b,Damage:0s}"},
		{"stone_hoe", "{id:\"minecraft:stone_hoe\",Count:1b,Damage:0s}"},
		{"diamond_chestplate", "{id:\"minecraft:diamond_chestplate\",Count:1b,Damage:0s}"},
		{"stone", "{id:\"minecraft:stone\",Count:1b,Damage:0s}"},
		{"custom_modifiers", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ String.format(MODIFIER, "generic.attackDamage", "2.5d", 0, 1) + ","
			+ String.format(MODIFIER, "generic.movementSpeed", "0.125d", 1, 2) + ","
			+ String.format(MODIFIER, "generic.maxHealth", "0.333d", 2, 3) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "-1.0d", 0, 4) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "0.0d", 0, 5) + ","
			+ String.format(MODIFIER, "generic.knockbackResistance", "0.125d", 0, 6) + "]}}"},
		{"empty_modifiers", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:[]}}"},
		{"block_lists", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{Unbreakable:1b,"
			+ "CanDestroy:[\"minecraft:stone\",\"dirt\",\"1\",\"minecraft:STONE\",\"redstone_wire\",\"nothing\"],"
			+ "CanPlaceOn:[\"minecraft:wool\",\"planks\"]}}"},
		{"hidden_all", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{HideFlags:30,Unbreakable:1b,"
			+ "CanDestroy:[\"stone\"],CanPlaceOn:[\"dirt\"]}}"},
		{"hidden_attributes", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{HideFlags:2,Unbreakable:1b}}"},
		{"unbreakable_zero", "{id:\"minecraft:iron_pickaxe\",Count:1b,Damage:0s,tag:{Unbreakable:0b}}"},
		{"no_name", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ "{AttributeName:\"generic.attackDamage\",Amount:3.0d,Operation:0,UUIDMost:1L,UUIDLeast:1L},"
			+ String.format(MODIFIER, "generic.maxHealth", "1.0d", 0, 2) + "]}}"},
		{"bad_operation", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ String.format(MODIFIER, "generic.attackDamage", "3.0d", 3, 1) + ","
			+ String.format(MODIFIER, "generic.maxHealth", "1.0d", 0, 2) + "]}}"},
		{"zero_uuid", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ "{AttributeName:\"generic.attackDamage\",Name:\"z\",Amount:3.0d,Operation:0,UUIDMost:0L,UUIDLeast:0L},"
			+ "{AttributeName:\"generic.maxHealth\",Name:\"z\",Amount:1.0d,Operation:0,UUIDMost:0L,UUIDLeast:7L},"
			+ "{AttributeName:\"generic.followRange\",Name:\"z\",Amount:2.0d,Operation:0}]}}"},
		{"zero_least", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ "{AttributeName:\"generic.attackDamage\",Name:\"z\",Amount:3.0d,Operation:0,UUIDMost:5L,UUIDLeast:0L},"
			+ String.format(MODIFIER, "generic.maxHealth", "1.0d", 0, 2) + "]}}"},
		{"empty_name", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ "{AttributeName:\"generic.attackDamage\",Name:\"\",Amount:3.0d,Operation:0,UUIDMost:5L,UUIDLeast:1L},"
			+ String.format(MODIFIER, "generic.maxHealth", "1.0d", 0, 2) + "]}}"},
		{"many_values", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{AttributeModifiers:["
			+ String.format(MODIFIER, "generic.attackDamage", "1.0d", 0, 9) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "2.0d", 0, 3) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "3.0d", 0, 12) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "4.0d", 0, 6) + ","
			+ String.format(MODIFIER, "generic.attackDamage", "5.0d", 0, 2) + ","
			+ String.format(MODIFIER, "foo.bar", "1.5d", 0, 8) + "]}}"},
		{"sharpness_smite", "{id:\"minecraft:diamond_sword\",Count:1b,Damage:0s,tag:{ench:[{id:16s,lvl:2s},{id:17s,lvl:5s},{id:18s,lvl:5s}]}}"},
		{"sharpness_axe", "{id:\"minecraft:diamond_axe\",Count:1b,Damage:0s,tag:{ench:[{id:16s,lvl:3s}]}}"},
		{"sharpness_stick", "{id:\"minecraft:stick\",Count:1b,Damage:0s,tag:{ench:[{id:16s,lvl:3s}]}}"},
		{"weapon_uuid", "{id:\"minecraft:stick\",Count:1b,Damage:0s,tag:{ench:[{id:16s,lvl:1s}],AttributeModifiers:["
			+ "{AttributeName:\"generic.attackDamage\",Name:\"w\",Amount:2.0d,Operation:0,UUIDMost:-3801225194067177672L,UUIDLeast:-6586624321849018929L},"
			+ "{AttributeName:\"generic.attackDamage\",Name:\"w\",Amount:2.0d,Operation:1,UUIDMost:5L,UUIDLeast:1L}]}}"},
		{"lore_and_lists", "{id:\"minecraft:iron_sword\",Count:1b,Damage:0s,tag:{display:{Lore:[\"line\"]},"
			+ "ench:[{id:16s,lvl:1s}],CanDestroy:[\"stone\"]}}"},
		// brew_ samples are compared with their name line too (tooltip.rs, brewing tooltips test).
		{"brew_swiftness", "{id:\"minecraft:potion\",Count:1b,Damage:8194s}"},
		{"brew_swiftness_2", "{id:\"minecraft:potion\",Count:1b,Damage:8226s}"},
		{"brew_swiftness_long", "{id:\"minecraft:potion\",Count:1b,Damage:8258s}"},
		{"brew_splash_swiftness", "{id:\"minecraft:potion\",Count:1b,Damage:16386s}"},
		{"brew_poison", "{id:\"minecraft:potion\",Count:1b,Damage:8196s}"},
		{"brew_splash_poison", "{id:\"minecraft:potion\",Count:1b,Damage:16388s}"},
		{"brew_healing", "{id:\"minecraft:potion\",Count:1b,Damage:8197s}"},
		{"brew_healing_2", "{id:\"minecraft:potion\",Count:1b,Damage:8229s}"},
		{"brew_awkward", "{id:\"minecraft:potion\",Count:1b,Damage:16s}"},
		{"brew_mundane", "{id:\"minecraft:potion\",Count:1b,Damage:64s}"},
		{"brew_water", "{id:\"minecraft:potion\",Count:1b,Damage:0s}"},
		{"brew_custom_poison", "{id:\"minecraft:potion\",Count:1b,Damage:0s,tag:{CustomPotionEffects:["
			+ "{Id:19b,Amplifier:1b,Duration:600}]}}"},
		{"brew_custom_on_swiftness", "{id:\"minecraft:potion\",Count:1b,Damage:8194s,tag:{CustomPotionEffects:["
			+ "{Id:19b,Amplifier:1b,Duration:600}]}}"},
		{"brew_custom_on_awkward", "{id:\"minecraft:potion\",Count:1b,Damage:16s,tag:{CustomPotionEffects:["
			+ "{Id:19b,Amplifier:1b,Duration:600}]}}"},
		{"brew_custom_on_8192", "{id:\"minecraft:potion\",Count:1b,Damage:8192s,tag:{CustomPotionEffects:["
			+ "{Id:1b,Amplifier:0b,Duration:1200},{Id:5b,Amplifier:2b,Duration:200}]}}"},
		{"brew_custom_on_splash", "{id:\"minecraft:potion\",Count:1b,Damage:16384s,tag:{CustomPotionEffects:["
			+ "{Id:10b,Amplifier:0b,Duration:900}]}}"},
		{"brew_banner", "{id:\"minecraft:banner\",Count:1b,Damage:15s,tag:{BlockEntityTag:{Base:15,Patterns:["
			+ "{Pattern:\"cr\",Color:1},{Pattern:\"bs\",Color:1}]}}}"},
	};

	static void record(MinecraftClient mc) {
		String target = System.getProperty("mako.oracle.chat-item");
		if (target == null) {
			return;
		}
		ItemStack sword = new ItemStack(Item.byRawId(276), 1, 7);
		sword.setCustomName("Harbor Blade");
		sword.addEnchantment(Enchantment.byRawId(16), 3);
		sword.addEnchantment(Enchantment.byRawId(34), 2);
		sword.putSubNbt("HideFlags", new NbtInt(2));
		NbtList lore = new NbtList();
		lore.add(new NbtString("Forged by the tide"));
		lore.add(new NbtString("Keep a \"steady\" hand"));
		sword.getNbt().getCompound("display").put("Lore", lore);
		ItemStack wool = new ItemStack(Item.byRawId(35), 2, 14);
		EnchantedBookItem book = (EnchantedBookItem) Item.byRawId(403);
		ItemStack enchantedBook = book.getAsItemStack(new EnchantmentLevelEntry(Enchantment.byRawId(16), 3));

		JsonObject fixture = new JsonObject();
		add(fixture, "enchanted", sword, mc);
		add(fixture, "variant", wool, mc);
		add(fixture, "book", enchantedBook, mc);
		TreeMap<String, Integer> registry = new TreeMap<>();
		for (Item item : Item.REGISTRY) {
			registry.put(Item.REGISTRY.getIdentifier(item).toString(), Item.getRawId(item));
		}
		JsonObject tooltips = new JsonObject();
		for (String[] sample : TOOLTIP_SAMPLES) {
			ItemStack stack;
			try {
				stack = ItemStack.fromNbt(StringNbtReader.parse(sample[1]));
			} catch (NbtException e) {
				throw new IllegalStateException(sample[0], e);
			}
			JsonObject entry = new JsonObject();
			entry.addProperty("slot", Oracle.wire(stack));
			entry.add("tooltip", GSON.toJsonTree(stack.getTooltip(mc.player, false)));
			tooltips.add(sample[0], entry);
		}
		for (int id = 0; id < 256; id++) {
			ItemStack egg = new ItemStack(Item.byRawId(383), 1, id);
			JsonObject entry = new JsonObject();
			entry.addProperty("slot", Oracle.wire(egg));
			entry.add("tooltip", GSON.toJsonTree(egg.getTooltip(mc.player, false)));
			tooltips.add("brew_egg_" + id, entry);
		}
		for (int effect = 1; effect <= 23; effect++) {
			for (int amplifier = 0; amplifier <= 2; amplifier++) {
				String nbt = "{id:\"minecraft:potion\",Count:1b,Damage:8192s,tag:{CustomPotionEffects:[{Id:" + effect
						+ "b,Amplifier:" + amplifier + "b,Duration:600}]}}";
				ItemStack potion;
				try {
					potion = ItemStack.fromNbt(StringNbtReader.parse(nbt));
				} catch (NbtException e) {
					throw new IllegalStateException(nbt, e);
				}
				JsonObject entry = new JsonObject();
				entry.addProperty("slot", Oracle.wire(potion));
				entry.add("tooltip", GSON.toJsonTree(potion.getTooltip(mc.player, false)));
				tooltips.add("brew_fx_" + effect + "_" + amplifier, entry);
			}
		}
		try {
			try (Writer writer = Files.newBufferedWriter(new File(target, "chat-show-item.json").toPath(), StandardCharsets.UTF_8)) {
				GSON.toJson(fixture, writer);
			}
			try (Writer writer = Files.newBufferedWriter(new File(target, "tooltips-189.json").toPath(), StandardCharsets.UTF_8)) {
				GSON.toJson(tooltips, writer);
			}
			try (Writer writer = Files.newBufferedWriter(new File(target, "block-keys-189.txt").toPath(), StandardCharsets.UTF_8)) {
				for (int id = 0; id < 256; id++) {
					Block block = Block.getById(id);
					if (block != null && (id == 0 || Block.getIdByBlock(block) == id)) {
						writer.write(id + " " + block.getTranslationKey() + "\n");
					}
				}
			}
			try (Writer writer = Files.newBufferedWriter(new File(target, "item-registry-189.txt").toPath(), StandardCharsets.UTF_8)) {
				for (Map.Entry<String, Integer> item : registry.entrySet()) {
					writer.write(item.getKey() + " " + item.getValue() + "\n");
				}
			}
			RenderRangeProbe.write(mc, new File(target));
		} catch (IOException e) {
			throw new IllegalStateException(e);
		}
	}

	private static void add(JsonObject fixture, String key, ItemStack stack, MinecraftClient mc) {
		Text component = stack.toHoverableText();
		String value = component.getStyle().getHoverEvent().getValue().asUnformattedString();
		ItemStack decoded;
		try {
			decoded = ItemStack.fromNbt(StringNbtReader.parse(value));
		} catch (NbtException e) {
			throw new IllegalStateException(e);
		}
		JsonObject sample = new JsonObject();
		sample.add("component", new JsonParser().parse(Text.Serializer.serialize(component)));
		sample.addProperty("slot", Oracle.wire(decoded));
		sample.add("tooltip", GSON.toJsonTree(decoded.getTooltip(mc.player, false)));
		fixture.add(key, sample);
	}
}
