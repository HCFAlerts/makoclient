package eu.makoclient.oracle;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.mojang.authlib.GameProfile;
import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.UUID;
import java.util.function.Consumer;
import java.util.function.Supplier;
import net.minecraft.block.Blocks;
import net.minecraft.client.MinecraftClient;
import net.minecraft.entity.Entity;
import net.minecraft.entity.EntityType;
import net.minecraft.entity.ExperienceOrbEntity;
import net.minecraft.entity.FallingBlockEntity;
import net.minecraft.entity.decoration.ItemFrameEntity;
import net.minecraft.entity.decoration.painting.PaintingEntity;
import net.minecraft.entity.mob.GuardianEntity;
import net.minecraft.entity.mob.SkeletonEntity;
import net.minecraft.entity.mob.ZombieEntity;
import net.minecraft.entity.passive.PassiveEntity;
import net.minecraft.entity.player.OtherClientPlayerEntity;
import net.minecraft.entity.projectile.FishingBobberEntity;
import net.minecraft.nbt.NbtCompound;
import net.minecraft.util.math.BlockPos;
import net.minecraft.util.math.Box;
import net.minecraft.util.math.Direction;
import net.minecraft.world.World;

final class RenderRangeProbe {
	private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
	private static final double FAR = 1.0e9;

	private RenderRangeProbe() {
	}

	static void write(MinecraftClient mc, File target) {
		World world = mc.world;
		JsonArray out = new JsonArray();
		for (String name : EntityType.getEntityNames()) {
			add(out, name, name, world, null);
		}
		add(out, "Player", null, world, null);
		add(out, "Zombie.baby", "Zombie", world, e -> ((ZombieEntity) e).setBaby(true));
		add(out, "Pig.baby", "Pig", world, e -> ((PassiveEntity) e).setAge(-24000));
		add(out, "Skeleton.wither", "Skeleton", world, e -> ((SkeletonEntity) e).setType(1));
		add(out, "Guardian.elder", "Guardian", world, e -> ((GuardianEntity) e).setElder(true));
		for (int size : new int[] {1, 2, 4}) {
			add(out, "Slime." + size, "Slime", world, e -> slimeSize(e, size));
			add(out, "LavaSlime." + size, "LavaSlime", world, e -> slimeSize(e, size));
		}
		made(out, "XPOrb.network", () -> new ExperienceOrbEntity(world, 0.5, 100.0, 0.5, 5));
		made(out, "FallingSand.network", () -> new FallingBlockEntity(world, 0.5, 100.0, 0.5, Blocks.SAND.getDefaultState()));
		made(out, "FishingBobber.world", () -> new FishingBobberEntity(world));
		for (Direction facing : new Direction[] {Direction.NORTH, Direction.EAST, Direction.SOUTH, Direction.WEST}) {
			BlockPos at = new BlockPos(0, 100, 0);
			made(out, "ItemFrame." + facing.getName(), () -> new ItemFrameEntity(world, at, facing));
			for (String motive : new String[] {"Kebab", "Pool", "Wanderer", "Fighters", "Pointer", "Skeleton"}) {
				made(out, "Painting." + motive + "." + facing.getName(), () -> new PaintingEntity(world, at, facing, motive));
			}
		}
		try (Writer writer = Files.newBufferedWriter(new File(target, "render-range-189.json").toPath(), StandardCharsets.UTF_8)) {
			GSON.toJson(out, writer);
		} catch (IOException e) {
			throw new UncheckedIOException(e);
		}
	}

	private static void slimeSize(Entity entity, int size) {
		NbtCompound tag = new NbtCompound();
		entity.writePlayerData(tag);
		tag.putInt("Size", size - 1);
		entity.fromNbt(tag);
	}

	private static void add(JsonArray out, String label, String name, World world, Consumer<Entity> tweak) {
		measure(out, label, () -> name == null
			? new OtherClientPlayerEntity(world, new GameProfile(new UUID(1L, 2L), "probe"))
			: EntityType.createInstanceFromName(name, world), entity -> {
				entity.updatePosition(0.0, 100.0, 0.0);
				if (tweak != null) {
					tweak.accept(entity);
					entity.updatePosition(0.0, 100.0, 0.0);
				}
			});
	}

	private static void made(JsonArray out, String label, Supplier<Entity> make) {
		measure(out, label, make, entity -> {
		});
	}

	private static void measure(JsonArray out, String label, Supplier<Entity> make, Consumer<Entity> place) {
		JsonObject row = new JsonObject();
		row.addProperty("name", label);
		try {
			Entity entity = make.get();
			if (entity == null) {
				row.addProperty("error", "no instance");
				out.add(row);
				return;
			}
			place.accept(entity);
			Box box = entity.getBoundingBox();
			row.addProperty("width", Float.floatToRawIntBits(entity.width));
			row.addProperty("height", Float.floatToRawIntBits(entity.height));
			row.addProperty("box", Long.toHexString(Double.doubleToRawLongBits(box.maxX - box.minX)) + " "
				+ Long.toHexString(Double.doubleToRawLongBits(box.maxY - box.minY)) + " "
				+ Long.toHexString(Double.doubleToRawLongBits(box.maxZ - box.minZ)));
			row.addProperty("multiplier", Long.toHexString(Double.doubleToRawLongBits(entity.renderDistanceMultiplier)));
			row.addProperty("at_zero", entity.shouldRender(0.0));
			if (entity.shouldRender(FAR)) {
				row.addProperty("always", true);
			} else {
				double lo = 0.0;
				double hi = FAR;
				for (int n = 0; n < 200 && lo < hi; n++) {
					double mid = lo + (hi - lo) / 2.0;
					if (mid == lo || mid == hi) {
						break;
					}
					if (entity.shouldRender(mid)) {
						lo = mid;
					} else {
						hi = mid;
					}
				}
				row.addProperty("last_shown_sq", Long.toHexString(Double.doubleToRawLongBits(lo)));
				row.addProperty("first_hidden_sq", Long.toHexString(Double.doubleToRawLongBits(hi)));
				row.addProperty("range", Math.sqrt(hi));
			}
		} catch (RuntimeException e) {
			row.addProperty("error", e.toString());
		}
		out.add(row);
	}
}
