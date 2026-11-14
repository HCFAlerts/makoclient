package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.Oracle;
import net.minecraft.client.network.ClientPlayNetworkHandler;
import net.minecraft.network.Packet;
import net.minecraft.network.packet.s2c.play.BlockUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.ChatMessageS2CPacket;
import net.minecraft.network.packet.s2c.play.ChunkDeltaUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.CloseScreenS2CPacket;
import net.minecraft.network.packet.s2c.play.ConfirmGuiActionS2CPacket;
import net.minecraft.network.packet.s2c.play.EntityStatusS2CPacket;
import net.minecraft.network.packet.s2c.play.EntityVelocityUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.HealthUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.InventoryS2CPacket;
import net.minecraft.network.packet.s2c.play.OpenScreenS2CPacket;
import net.minecraft.network.packet.s2c.play.PlaySoundIdS2CPacket;
import net.minecraft.network.packet.s2c.play.ScreenHandlerPropertyUpdateS2CPacket;
import net.minecraft.network.packet.s2c.play.ScreenHandlerSlotUpdateS2CPacket;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ClientPlayNetworkHandler.class)
public abstract class ClientPlayNetworkHandlerMixin {
	@Inject(method = "onChatMessage", at = @At("HEAD"))
	private void makoOracleChat(ChatMessageS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedChat(packet);
	}

	@Inject(method = "sendPacket", at = @At("HEAD"))
	private void makoOracleSent(Packet<?> packet, CallbackInfo ci) {
		Oracle.get().sent(packet);
	}

	@Inject(method = "onScreenHandlerSlotUpdate", at = @At("HEAD"))
	private void makoOracleSlot(ScreenHandlerSlotUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedSlot(packet);
	}

	@Inject(method = "onEntityStatus", at = @At("HEAD"))
	private void makoOracleStatus(EntityStatusS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedStatus(packet);
	}

	@Inject(method = "onVelocityUpdate", at = @At("HEAD"))
	private void makoOracleVelocity(EntityVelocityUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedVelocity(packet);
	}

	@Inject(method = "onPlaySound", at = @At("HEAD"))
	private void makoOracleSoundStart(PlaySoundIdS2CPacket packet, CallbackInfo ci) {
		Oracle.get().soundPacket(true);
	}

	@Inject(method = "onPlaySound", at = @At("RETURN"))
	private void makoOracleSoundEnd(PlaySoundIdS2CPacket packet, CallbackInfo ci) {
		Oracle.get().soundPacket(false);
	}

	@Inject(method = "onHealthUpdate", at = @At("HEAD"))
	private void makoOracleHealth(HealthUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedHealth(packet);
	}

	@Inject(method = "onInventory", at = @At("HEAD"))
	private void makoOracleItems(InventoryS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedItems(packet);
	}

	@Inject(method = "onOpenScreen", at = @At("HEAD"))
	private void makoOracleOpen(OpenScreenS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedOpen(packet);
	}

	@Inject(method = "onCloseScreen", at = @At("HEAD"))
	private void makoOracleClose(CloseScreenS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedClose(packet);
	}

	@Inject(method = "onGuiActionConfirm", at = @At("HEAD"))
	private void makoOracleConfirm(ConfirmGuiActionS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedConfirm(packet);
	}

	@Inject(method = "onScreenHandlerPropertyUpdate", at = @At("HEAD"))
	private void makoOracleProperty(ScreenHandlerPropertyUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedProperty(packet);
	}

	@Inject(method = "onBlockUpdate", at = @At("HEAD"))
	private void makoOracleBlockUpdate(BlockUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedBlockUpdate(packet);
	}

	@Inject(method = "onChunkDeltaUpdate", at = @At("HEAD"))
	private void makoOracleChunkDelta(ChunkDeltaUpdateS2CPacket packet, CallbackInfo ci) {
		Oracle.get().receivedChunkDelta(packet);
	}
}
