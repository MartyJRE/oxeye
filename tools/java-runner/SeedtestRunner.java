import java.io.BufferedOutputStream;
import java.io.BufferedReader;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;

import org.json.JSONArray;
import org.json.JSONObject;

import ninjabrainbot.event.ObservableField;
import ninjabrainbot.io.preferences.enums.McVersion;
import ninjabrainbot.model.datastate.calculator.Calculator;
import ninjabrainbot.model.datastate.calculator.CalculatorResult;
import ninjabrainbot.model.datastate.common.DetachedDomainModel;
import ninjabrainbot.model.datastate.common.DetailedPlayerPosition;
import ninjabrainbot.model.datastate.common.IPlayerPosition;
import ninjabrainbot.model.datastate.divine.DivineContext;
import ninjabrainbot.model.datastate.endereye.F3CData;
import ninjabrainbot.model.datastate.endereye.IEnderEyeThrow;
import ninjabrainbot.model.datastate.endereye.NormalEnderEyeThrow;
import ninjabrainbot.model.datastate.statistics.Posterior;
import ninjabrainbot.model.datastate.stronghold.ChunkPrediction;
import ninjabrainbot.model.domainmodel.ListComponent;
import ninjabrainbot.model.environmentstate.CalculatorSettings;
import ninjabrainbot.model.environmentstate.StandardDeviationSettings;
import ninjabrainbot.util.Logger;

/**
 * Headless Ninjabrain Bot calculator for oxeye-seedtest. Reads one JSON request per line on stdin:
 * {"id": 7, "version": "PRE_119", "sigma": 0.01, "throws": ["/execute in minecraft:overworld run tp @s ...", ...]}
 * and writes one JSON line per request to stdout: {"id": 7, "success": true, "x": 12, "z": -130, "weight": 0.93}.
 * Throws are built exactly like the clipboard path of the app (CoordinateInputSource, then NormalEnderEyeThrow
 * with the default crosshair correction of 0).
 */
public class SeedtestRunner {

	public static void main(String[] args) throws Exception {
		Logger.enabled = false;
		PrintStream out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out), 1 << 16), false, "UTF-8");
		// Keep stray prints of the calculator off the protocol channel.
		System.setOut(System.err);
		BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
		String line;
		while ((line = in.readLine()) != null) {
			if (line.isEmpty())
				continue;
			out.println(handle(new JSONObject(line)).toString());
		}
		out.flush();
	}

	static JSONObject handle(JSONObject request) {
		JSONObject response = new JSONObject().put("id", request.getLong("id"));
		McVersion version = McVersion.valueOf(request.getString("version"));
		// Sigma preferences are floats in the app.
		double sigma = (float) request.getDouble("sigma");
		StandardDeviationSettings sds = new StandardDeviationSettings(sigma, sigma, 0.03f, 0.001f);
		ListComponent<IEnderEyeThrow> throwList = new ListComponent<>("throws", new DetachedDomainModel(), 100);
		DetailedPlayerPosition last = null;
		JSONArray throwStrings = request.getJSONArray("throws");
		for (int i = 0; i < throwStrings.length(); i++) {
			F3CData f3c = F3CData.tryParseF3CString(throwStrings.getString(i));
			if (f3c == null)
				return response.put("error", "unparsable F3+C: " + throwStrings.getString(i));
			last = new DetailedPlayerPosition(f3c.x, f3c.y, f3c.z, f3c.horizontalAngle, f3c.verticalAngle, f3c.dimension);
			throwList.add(new NormalEnderEyeThrow(last, 0));
		}
		Calculator calculator = new Calculator(new CalculatorSettings(true, version), sds);
		Posterior posterior = calculator.getPosterior(throwList.get(), new DivineContext(new DetachedDomainModel()));
		if (posterior == null)
			return response.put("success", false);
		CalculatorResult result = new CalculatorResult(posterior, throwList.get(), new ObservableField<IPlayerPosition>(last), 5, version);
		ChunkPrediction best = result.getBestPrediction();
		response.put("success", result.success());
		if (result.success())
			response.put("x", best.chunk.x).put("z", best.chunk.z).put("weight", best.chunk.weight);
		result.dispose();
		return response;
	}

}
