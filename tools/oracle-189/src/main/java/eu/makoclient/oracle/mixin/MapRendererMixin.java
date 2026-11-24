package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.HandProbe;
import net.minecraft.client.gui.MapRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MapRenderer.class)
public abstract class MapRendererMixin {
	@Inject(method = "draw", at = @At("HEAD"))
	private void makoRecordMapDraw(CallbackInfo ci) {
		HandProbe.recordGl("map_card");
	}
}
